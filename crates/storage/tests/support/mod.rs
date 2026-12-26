//! A tiny S3-compatible server: enough of PUT, GET, HEAD, DELETE, and Range for the tests.

use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
};

#[derive(Default)]
pub struct State {
    pub objects: HashMap<String, Vec<u8>>,
    pub requests: Vec<String>,
    /// Answer every request with this status while set.
    pub fail_with: Option<u16>,
}

pub struct MockServer {
    pub endpoint: String,
    pub state: Arc<Mutex<State>>,
}

impl MockServer {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new(State::default()));
        let shared = state.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let shared = shared.clone();
                std::thread::spawn(move || serve(stream, shared));
            }
        });
        Self { endpoint, state }
    }
}

fn serve(stream: TcpStream, state: Arc<Mutex<State>>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut writer = stream;
    loop {
        let mut request_line = String::new();
        if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
            return;
        }
        let mut parts = request_line.split_whitespace();
        let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let (mut length, mut range) = (0usize, None);
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header).unwrap_or(0) == 0 || header.trim().is_empty() {
                break;
            }
            let lower = header.to_ascii_lowercase();
            if let Some(value) = lower.strip_prefix("content-length:") {
                length = value.trim().parse().unwrap_or(0);
            }
            if let Some(value) = lower.strip_prefix("range: bytes=") {
                range = value
                    .trim()
                    .split_once('-')
                    .map(|(start, end)| (start.parse::<usize>().unwrap_or(0), end.parse::<usize>().ok()));
            }
        }
        let mut body = vec![0; length];
        if reader.read_exact(&mut body).is_err() {
            return;
        }
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let key = path.trim_start_matches('/').to_string();

        let mut state = state.lock().unwrap();
        state.requests.push(format!("{method} {key}"));
        let (status, content, total) = if let Some(status) = state.fail_with {
            (status, Vec::new(), 0)
        } else if !query.contains("X-Amz-Signature=") {
            (403, Vec::new(), 0)
        } else {
            match method {
                "PUT" => {
                    state.objects.insert(key, body);
                    (200, Vec::new(), 0)
                }
                "DELETE" => {
                    state.objects.remove(&key);
                    (204, Vec::new(), 0)
                }
                "GET" | "HEAD" => match state.objects.get(&key) {
                    Some(object) => match range {
                        Some((start, end)) => {
                            let end = end.unwrap_or(object.len() - 1).min(object.len() - 1);
                            (206, object[start..=end].to_vec(), object.len())
                        }
                        None => (200, object.clone(), object.len()),
                    },
                    None => (404, Vec::new(), 0),
                },
                _ => (405, Vec::new(), 0),
            }
        };
        drop(state);

        let length = if method == "HEAD" { total } else { content.len() };
        let mut response = format!("HTTP/1.1 {status} X\r\nContent-Length: {length}\r\n");
        if status == 206 {
            response += &format!("Content-Range: bytes */{total}\r\n");
        }
        response += "\r\n";
        if writer.write_all(response.as_bytes()).is_err() {
            return;
        }
        if method != "HEAD" && writer.write_all(&content).is_err() {
            return;
        }
    }
}
