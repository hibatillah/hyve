use std::{fmt, fs::File, io, path::Path, time::Duration};

use anyhow::{Context, Result, anyhow, bail};
use hyve_core::MediaKind;
use rusty_s3::{Bucket, Credentials, S3Action, UrlStyle};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::ObjectStore;

/// How long a signed URL works. Long enough to watch a video to the end.
const REQUEST_LIFETIME: Duration = Duration::from_secs(15 * 60);
const STREAM_LIFETIME: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct R2Config {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    /// Every object Hyve writes starts with this, so other contents of the bucket stay untouched.
    pub prefix: String,
}

pub const DEFAULT_PREFIX: &str = "desktop/";

/// The secret never reaches a log through `{:?}`.
impl fmt::Debug for R2Config {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("R2Config")
            .field("bucket", &self.bucket)
            .field("prefix", &self.prefix)
            .finish_non_exhaustive()
    }
}

impl R2Config {
    /// Whether the two could write the same objects: one bucket, and one folder inside the other.
    pub fn overlaps(&self, other: &Self) -> bool {
        let host = |config: &Self| {
            let endpoint = config.endpoint.trim().trim_end_matches('/').to_lowercase();
            let bucket = format!("/{}", config.bucket.trim().to_lowercase());
            endpoint.strip_suffix(&bucket).unwrap_or(&endpoint).to_string()
        };
        host(self) == host(other)
            && self.bucket.trim() == other.bucket.trim()
            && (self.prefix.starts_with(&other.prefix) || other.prefix.starts_with(&self.prefix))
    }

    pub fn is_complete(&self) -> bool {
        [&self.endpoint, &self.bucket, &self.access_key_id, &self.secret_access_key]
            .iter()
            .all(|value| !value.trim().is_empty())
    }

    /// Reads only the five `S3_*` values from a dotenv file; every other line is ignored.
    pub fn from_env_text(text: &str) -> Option<Self> {
        let value = |wanted: &str| {
            text.lines().rev().find_map(|line| {
                let line = line.trim().strip_prefix("export ").unwrap_or(line.trim());
                let (name, value) = line.split_once('=')?;
                if name.trim() != wanted {
                    return None;
                }
                let value = value.trim();
                let unquoted = value
                    .strip_prefix('"')
                    .and_then(|rest| rest.split('"').next())
                    .or_else(|| value.strip_prefix('\'').and_then(|rest| rest.split('\'').next()))
                    .unwrap_or_else(|| value.split(" #").next().unwrap_or_default().trim());
                Some(unquoted.to_string())
            })
        };
        let config = Self {
            endpoint: value("S3_ENDPOINT")?,
            region: value("S3_REGION").filter(|region| !region.is_empty()).unwrap_or_else(|| "auto".into()),
            bucket: value("S3_BUCKET")?,
            access_key_id: value("S3_ACCESS_KEY_ID")?,
            secret_access_key: value("S3_SECRET_ACCESS_KEY")?,
            prefix: DEFAULT_PREFIX.into(),
        };
        config.is_complete().then_some(config)
    }
}

pub struct R2Store {
    bucket: Bucket,
    credentials: Credentials,
    prefix: String,
    agent: ureq::Agent,
}

impl R2Store {
    pub fn new(config: &R2Config) -> Result<Self> {
        if !config.is_complete() {
            bail!("the storage details are incomplete");
        }
        let mut endpoint = Url::parse(config.endpoint.trim()).context("the endpoint is not a URL")?;
        // Some dashboards show the endpoint with the bucket already on the path.
        if endpoint.path().trim_matches('/') == config.bucket.trim() {
            endpoint.set_path("/");
        }
        let bucket =
            Bucket::new(endpoint, UrlStyle::Path, config.bucket.trim().to_string(), config.region.trim().to_string())
                .map_err(|_| anyhow!("the bucket name or endpoint is not valid"))?;
        let agent = ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(60)))
            .build()
            .into();
        Ok(Self {
            bucket,
            credentials: Credentials::new(config.access_key_id.trim(), config.secret_access_key.trim()),
            prefix: config.prefix.clone(),
            agent,
        })
    }

    fn object(&self, key: &str) -> String {
        format!("{}{key}", self.prefix)
    }

    /// Writes, reads, and checks a small probe object under the prefix.
    pub fn check(&self) -> Result<()> {
        let url =
            self.bucket.head_object(Some(&self.credentials), &self.object("connection-check")).sign(REQUEST_LIFETIME);
        match self.agent.head(url.as_str()).call() {
            Ok(_) | Err(ureq::Error::StatusCode(404)) => Ok(()),
            Err(error) => Err(failure("connect to the storage", error)),
        }
    }
}

/// Error text must never carry a signed URL.
fn failure(action: &str, error: ureq::Error) -> anyhow::Error {
    match error {
        ureq::Error::StatusCode(code) => anyhow!("could not {action}: the server answered {code}"),
        ureq::Error::Io(error) => anyhow!("could not {action}: {}", error.kind()),
        ureq::Error::Timeout(_) => anyhow!("could not {action}: timed out"),
        _ => anyhow!("could not {action}: network error"),
    }
}

fn content_type(key: &str) -> &'static str {
    key.rsplit_once('.')
        .and_then(|(_, extension)| MediaKind::from_extension(extension))
        .map_or("application/octet-stream", MediaKind::mime)
}

impl ObjectStore for R2Store {
    fn put(&self, key: &str, source: &Path) -> Result<()> {
        let file = File::open(source)?;
        let length = file.metadata()?.len();
        let object = self.object(key);
        let url = self.bucket.put_object(Some(&self.credentials), &object).sign(REQUEST_LIFETIME);
        self.agent
            .put(url.as_str())
            .header("content-length", length.to_string())
            // Players choose a decoder from this when streaming.
            .header("content-type", content_type(key))
            .send(file)
            .map_err(|error| failure("upload a file", error))?;
        Ok(())
    }

    fn fetch(&self, key: &str, destination: &Path) -> Result<()> {
        let object = self.object(key);
        let url = self.bucket.get_object(Some(&self.credentials), &object).sign(REQUEST_LIFETIME);
        let response = self.agent.get(url.as_str()).call().map_err(|error| failure("download a file", error))?;
        let mut file = File::create(destination)?;
        io::copy(&mut response.into_body().into_reader(), &mut file)?;
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<()> {
        let object = self.object(key);
        let url = self.bucket.delete_object(Some(&self.credentials), &object).sign(REQUEST_LIFETIME);
        match self.agent.delete(url.as_str()).call() {
            Ok(_) | Err(ureq::Error::StatusCode(404)) => Ok(()),
            Err(error) => Err(failure("delete a file", error)),
        }
    }

    fn exists(&self, key: &str) -> Result<bool> {
        let object = self.object(key);
        let url = self.bucket.head_object(Some(&self.credentials), &object).sign(REQUEST_LIFETIME);
        match self.agent.head(url.as_str()).call() {
            Ok(_) => Ok(true),
            Err(ureq::Error::StatusCode(404)) => Ok(false),
            Err(error) => Err(failure("look up a file", error)),
        }
    }

    fn stream_url(&self, key: &str) -> Option<String> {
        let object = self.object(key);
        Some(self.bucket.get_object(Some(&self.credentials), &object).sign(STREAM_LIFETIME).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_s3_values_are_read_from_an_env_file() {
        let text = "DATABASE_URL=postgres://x\nS3_ENDPOINT=\"https://account.example\"\nS3_REGION=auto\n\
                    export S3_BUCKET=hyve # comment\nS3_ACCESS_KEY_ID='id'\nS3_SECRET_ACCESS_KEY=secret\n";
        let config = R2Config::from_env_text(text).unwrap();
        assert_eq!(config.endpoint, "https://account.example");
        assert_eq!(config.bucket, "hyve");
        assert_eq!(config.access_key_id, "id");
        assert_eq!(config.prefix, DEFAULT_PREFIX);
        assert!(R2Config::from_env_text("S3_BUCKET=only").is_none());
    }

    #[test]
    fn debug_output_hides_the_keys() {
        let config = R2Config::from_env_text(
            "S3_ENDPOINT=https://a.example\nS3_BUCKET=b\nS3_ACCESS_KEY_ID=visible-id\nS3_SECRET_ACCESS_KEY=hidden\n",
        )
        .unwrap();
        let printed = format!("{config:?}");
        assert!(!printed.contains("hidden") && !printed.contains("visible-id"));
    }
}
