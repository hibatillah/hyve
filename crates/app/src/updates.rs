//! Whether a newer release is published. Asked only when the user asks.

use std::time::Duration;

use anyhow::{Result, anyhow};

pub const LATEST_RELEASE: &str = "https://api.github.com/repos/hibatillah/hyve/releases/latest";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    NonePublished,
    UpToDate,
    Newer(String),
}

/// Waits for the network, so call it off the main thread.
pub fn check_for_update(url: &str, current: &str) -> Result<Update> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).build().into();
    let mut response = match agent.get(url).header("user-agent", "Hyve").call() {
        Ok(response) => response,
        Err(ureq::Error::StatusCode(404)) => return Ok(Update::NonePublished),
        Err(ureq::Error::StatusCode(code)) => {
            return Err(anyhow!("the update check failed: the server answered {code}"));
        }
        Err(_) => return Err(anyhow!("the update check failed: no connection")),
    };
    let release: serde_json::Value = serde_json::from_str(&response.body_mut().read_to_string()?)?;
    let tag = release["tag_name"].as_str().ok_or_else(|| anyhow!("the release has no version"))?;
    let latest = tag.trim_start_matches('v');
    Ok(if numbers(latest) > numbers(current) { Update::Newer(latest.to_string()) } else { Update::UpToDate })
}

fn numbers(version: &str) -> Vec<u64> {
    version.split('.').map(|part| part.parse().unwrap_or(0)).collect()
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
    };

    use super::*;

    /// Answers one request with `status` and `body`.
    fn serve(status: &str, body: &str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/latest", listener.local_addr().unwrap());
        let response =
            format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 4096]);
            stream.write_all(response.as_bytes()).unwrap();
        });
        url
    }

    #[test]
    fn versions_compare_as_numbers() {
        let release = r#"{"tag_name":"v0.10.0"}"#;
        assert_eq!(check_for_update(&serve("200 OK", release), "0.9.1").unwrap(), Update::Newer("0.10.0".into()));
        assert_eq!(check_for_update(&serve("200 OK", release), "0.10.0").unwrap(), Update::UpToDate);
        assert_eq!(check_for_update(&serve("404 Not Found", ""), "0.1.0").unwrap(), Update::NonePublished);
        assert!(check_for_update(&serve("500 Oops", ""), "0.1.0").is_err());
    }
}
