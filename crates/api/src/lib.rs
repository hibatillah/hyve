//! The local API the browser extension saves through. It listens on loopback only and needs a token.
//!
//! The server threads receive and store files; the library itself is only changed by whoever owns
//! the `App`, which takes each `Job` and calls `apply`.

use std::{
    fs::File,
    io::{BufRead, BufReader, Read},
    net::Ipv4Addr,
    path::{Path, PathBuf},
    sync::{
        Arc, RwLock,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender, SyncSender},
    },
    time::Duration,
};

use anyhow::{Context, Result, anyhow, bail};
use hyve_app::{Added, App, Change, ImportDetails, Importer, Prepared};
use hyve_core::{Destination, FolderId, SourcePost, filename};
use hyve_platform::credentials;
use serde::{Deserialize, Serialize};
use tiny_http::{Header, Method, Request, Response};

pub const PORT: u16 = 47813;
const BODY_LIMIT: u64 = 2 * 1024 * 1024 * 1024;
const DETAILS_LIMIT: u64 = 256 * 1024;
const ANSWER_WITHIN: Duration = Duration::from_secs(60);

/// What a save says about its file: the first line of the body, as JSON. The file follows.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct SaveDetails {
    file_name: String,
    name: Option<String>,
    link: Option<String>,
    folder_id: Option<i64>,
    tags: Vec<String>,
    post: Option<Post>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Post {
    platform: String,
    account: String,
    text: String,
    /// Milliseconds since 1970.
    posted_at: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct FolderChoice {
    pub id: i64,
    pub path: String,
}

/// Where a save can go.
#[derive(Debug, Serialize)]
pub struct Targets {
    pub folders: Vec<FolderChoice>,
    pub tags: Vec<String>,
}

/// Work for the thread that owns the library.
pub enum Job {
    Targets { reply: SyncSender<Targets> },
    Save { prepared: Box<Prepared>, details: Box<ImportDetails>, reply: SyncSender<Result<Added, String>> },
}

/// Does a job. Returns what was saved, so the screen can show it.
pub fn apply(app: &mut App, job: Job) -> Option<Added> {
    match job {
        Job::Targets { reply } => {
            let library = app.library();
            let folders = library
                .folders
                .iter()
                .map(|folder| FolderChoice { id: folder.id.0, path: library.folder_path(folder.id) })
                .collect();
            let tags = library.tags.iter().map(|tag| tag.name.clone()).collect();
            let _ = reply.send(Targets { folders, tags });
            None
        }
        Job::Save { prepared, details, reply } => {
            let mut change = Change::new("Saved from browser");
            let added = app.add(&prepared, Destination::default(), &[], &details, &mut change);
            app.commit(change);
            let saved = added.as_ref().ok().copied();
            let _ = reply.send(added.map_err(|error| format!("{error:#}")));
            saved
        }
    }
}

/// The token the extension is paired with, made on first use.
pub fn pairing_token(data_folder: &Path) -> Result<String> {
    match credentials::read(&credentials::target(credentials::PAIRING_TOKEN, data_folder))? {
        Some(token) => Ok(token),
        None => new_pairing_token(data_folder),
    }
}

/// Replaces the token, which unpairs the extension until it gets the new one.
pub fn new_pairing_token(data_folder: &Path) -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| anyhow!("no random numbers: {error}"))?;
    let token: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    credentials::write(&credentials::target(credentials::PAIRING_TOKEN, data_folder), &token)?;
    Ok(token)
}

struct Shared {
    token: RwLock<String>,
    importer: Importer,
    jobs: Sender<Job>,
    incoming: PathBuf,
    hosts: [String; 2],
}

pub struct Server {
    http: Arc<tiny_http::Server>,
    shared: Arc<Shared>,
    port: u16,
}

impl Server {
    /// Listens on `port` (0 picks a free one). Uploads pass through `incoming` while they are read.
    pub fn start(port: u16, token: String, importer: Importer, incoming: PathBuf) -> Result<(Self, Receiver<Job>)> {
        let http = tiny_http::Server::http((Ipv4Addr::LOCALHOST, port))
            .map_err(|error| anyhow!("port {port} is not available: {error}"))?;
        let port = http.server_addr().to_ip().context("not listening on an address")?.port();
        let http = Arc::new(http);
        let (jobs, queue) = mpsc::channel();
        let hosts = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
        let shared = Arc::new(Shared { token: RwLock::new(token), importer, jobs, incoming, hosts });
        let (accept, handler) = (http.clone(), shared.clone());
        std::thread::Builder::new().name("hyve-api".into()).spawn(move || {
            for request in accept.incoming_requests() {
                let shared = handler.clone();
                std::thread::spawn(move || serve(&shared, request));
            }
        })?;
        Ok((Self { http, shared, port }, queue))
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn set_token(&self, token: String) {
        *self.shared.token.write().unwrap_or_else(|poisoned| poisoned.into_inner()) = token;
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.http.unblock();
    }
}

/// A status and a message for the extension to show.
struct Refusal(u16, String);

fn refuse(status: u16, message: impl ToString) -> Refusal {
    Refusal(status, message.to_string())
}

fn serve(shared: &Shared, mut request: Request) {
    let (status, body) = match route(shared, &mut request) {
        Ok(body) => (200, body),
        Err(Refusal(status, message)) => {
            log::warn!(target: "hyve", "api: {status} {message}");
            (status, serde_json::json!({ "error": message }).to_string())
        }
    };
    let json = Header::from_bytes("content-type", "application/json").expect("a valid header");
    let _ = request.respond(Response::from_string(body).with_status_code(status).with_header(json));
}

fn header<'a>(request: &'a Request, name: &'static str) -> Option<&'a str> {
    request.headers().iter().find(|header| header.field.equiv(name)).map(|header| header.value.as_str())
}

/// Refuses web pages and anything without the token.
fn check(shared: &Shared, request: &Request) -> Result<(), Refusal> {
    // A web page that points its own host name at this computer is stopped here.
    if !header(request, "host").is_some_and(|host| shared.hosts.iter().any(|own| own == host)) {
        return Err(refuse(403, "wrong host"));
    }
    if let Some(origin) = header(request, "origin")
        && !["chrome-extension://", "moz-extension://"].iter().any(|scheme| origin.starts_with(scheme))
    {
        return Err(refuse(403, "web pages cannot use this"));
    }
    let given = header(request, "authorization").and_then(|value| value.strip_prefix("Bearer ")).unwrap_or_default();
    let token = shared.token.read().unwrap_or_else(|poisoned| poisoned.into_inner());
    // Compared in full, so the time taken says nothing about how much matched.
    let same = given.len() == token.len()
        && given.bytes().zip(token.bytes()).fold(0, |difference, (a, b)| difference | (a ^ b)) == 0;
    if !same {
        return Err(refuse(401, "the pairing code does not match; copy it again from Hyve's settings"));
    }
    Ok(())
}

fn route(shared: &Shared, request: &mut Request) -> Result<String, Refusal> {
    check(shared, request)?;
    match (request.method(), request.url()) {
        (Method::Get, "/v1/status") => {
            Ok(serde_json::json!({ "app": "Hyve", "version": env!("CARGO_PKG_VERSION") }).to_string())
        }
        (Method::Get, "/v1/targets") => {
            let (reply, answer) = mpsc::sync_channel(1);
            let targets = ask(shared, Job::Targets { reply }, answer)?;
            serde_json::to_string(&targets).map_err(|error| refuse(500, error))
        }
        (Method::Post, "/v1/save") => save(shared, request),
        _ => Err(refuse(404, "unknown request")),
    }
}

fn ask<T>(shared: &Shared, job: Job, answer: Receiver<T>) -> Result<T, Refusal> {
    let unavailable = || refuse(503, "Hyve is busy or closing; try again");
    shared.jobs.send(job).map_err(|_| unavailable())?;
    answer.recv_timeout(ANSWER_WITHIN).map_err(|_| unavailable())
}

/// A fresh folder per upload, removed when the upload is done.
struct Scratch(PathBuf);

impl Scratch {
    fn new(root: &Path) -> Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = root.join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn save(shared: &Shared, request: &mut Request) -> Result<String, Refusal> {
    if request.body_length().is_some_and(|length| length as u64 > BODY_LIMIT) {
        return Err(refuse(413, "the file is larger than 2 GB"));
    }
    let scratch = Scratch::new(&shared.incoming).map_err(|error| refuse(500, error))?;
    let (details, path) = receive(request.as_reader(), &scratch.0).map_err(|error| refuse(400, error))?;
    let prepared = shared.importer.prepare(&path).map_err(|error| refuse(422, format!("{error:#}")))?;
    let (reply, answer) = mpsc::sync_channel(1);
    let job = Job::Save { prepared: Box::new(prepared), details: Box::new(import_details(details)), reply };
    let added = ask(shared, job, answer)?.map_err(|error| refuse(500, error))?;
    Ok(serde_json::json!({ "id": added.id.0, "new": added.is_new }).to_string())
}

/// Splits the body into its details line and the file, written under its own name.
fn receive(body: &mut dyn Read, folder: &Path) -> Result<(SaveDetails, PathBuf)> {
    let mut body = BufReader::new(body);
    let mut line = Vec::new();
    (&mut body).take(DETAILS_LIMIT).read_until(b'\n', &mut line)?;
    if line.pop() != Some(b'\n') {
        bail!("the save has no details line");
    }
    let details: SaveDetails = serde_json::from_slice(&line).context("the details are not valid")?;
    // Only the last part is used, so a name can never point outside the folder.
    let given = details.file_name.rsplit(['/', '\\']).next().unwrap_or_default();
    let (stem, extension) = given.rsplit_once('.').unwrap_or((given, ""));
    let extension: String = extension.chars().filter(char::is_ascii_alphanumeric).take(8).collect();
    let path = folder.join(format!("{}.{extension}", filename::sanitize(stem)));
    let mut file = File::create(&path)?;
    let written = std::io::copy(&mut body.take(BODY_LIMIT + 1), &mut file)?;
    if written == 0 || written > BODY_LIMIT {
        bail!("the file is empty or larger than 2 GB");
    }
    Ok((details, path))
}

fn import_details(details: SaveDetails) -> ImportDetails {
    ImportDetails {
        name: details.name,
        link: details.link,
        source_post: details.post.map(|post| SourcePost {
            platform: post.platform,
            account: post.account,
            caption: post.text,
            posted_at: post.posted_at,
        }),
        folder_ids: details.folder_id.map(FolderId).into_iter().collect(),
        tag_names: details.tags,
    }
}
