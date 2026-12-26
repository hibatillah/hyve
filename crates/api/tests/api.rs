//! The extension's requests against a real library on its own data folder.

use std::{path::PathBuf, sync::mpsc::Receiver, thread};

use hyve_api::{Job, Server};
use hyve_app::App;
use hyve_platform::Paths;

struct Fixture {
    root: PathBuf,
    app: App,
    server: Server,
    jobs: Receiver<Job>,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("hyve-api-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let app = App::open(Paths::new(root.join("data"))).unwrap();
        let (server, jobs) = Server::start(0, "secret-token".into(), app.importer(), root.join("incoming")).unwrap();
        Self { root, app, server, jobs }
    }

    /// Sends a request while this thread answers the library jobs, as the app's main thread does.
    fn call(&mut self, method: &str, path: &str, headers: &[(&str, &str)], body: Vec<u8>) -> (u16, serde_json::Value) {
        let url = format!("http://127.0.0.1:{}{path}", self.server.port());
        let (method, headers) = (method.to_string(), headers.iter().map(|(a, b)| (a.to_string(), b.to_string())));
        let headers: Vec<(String, String)> = headers.collect();
        let client = thread::spawn(move || {
            let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
            let mut request = ureq::http::Request::builder().method(method.as_str()).uri(url);
            for (name, value) in &headers {
                request = request.header(name, value);
            }
            let mut response = agent.run(request.body(body).unwrap()).unwrap();
            let status = response.status().as_u16();
            (status, serde_json::from_str(&response.body_mut().read_to_string().unwrap()).unwrap())
        });
        while !client.is_finished() {
            if let Ok(job) = self.jobs.try_recv() {
                hyve_api::apply(&mut self.app, job);
            }
            thread::yield_now();
        }
        client.join().unwrap()
    }

    fn save(&mut self, details: &str, file: &[u8]) -> (u16, serde_json::Value) {
        let body = [details.as_bytes(), b"\n", file].concat();
        let headers = [("authorization", "Bearer secret-token"), ("origin", "chrome-extension://abc")];
        self.call("POST", "/v1/save", &headers, body)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn picture(fixture: &Fixture) -> Vec<u8> {
    let path = fixture.root.join("p.png");
    hyve_media::write_sample(&path, 3, 80).unwrap();
    std::fs::read(path).unwrap()
}

#[test]
fn a_post_is_saved_once_with_its_text_account_link_tags_and_folder() {
    let mut fixture = Fixture::new("save");
    let (folder, change) = fixture.app.create_folder("Posts", None).unwrap();
    fixture.app.commit(change);
    let file = picture(&fixture);
    let (status, targets) = fixture.call("GET", "/v1/targets", &[("authorization", "Bearer secret-token")], Vec::new());
    assert_eq!((status, targets["folders"][0]["path"].as_str()), (200, Some("Posts")));

    let details = format!(
        r#"{{"file_name":"../../shot.png","link":"https://x.com/a/status/1","folder_id":{},"tags":["blue"],
"post":{{"platform":"x","account":"a","text":"hello\nworld","posted_at":1000}}}}"#,
        folder.0
    )
    .replace('\n', "");
    let (status, answer) = fixture.save(&details, &file);
    assert_eq!((status, answer["new"].as_bool()), (200, Some(true)), "{answer}");
    let (status, again) = fixture.save(&details, &file);
    assert_eq!((status, again["new"].as_bool()), (200, Some(false)));
    assert_eq!(again["id"], answer["id"]);

    let library = fixture.app.library();
    assert_eq!(library.items.len(), 1);
    let item = library.items.values().next().unwrap();
    assert_eq!(item.name, "shot", "only the last part of the file name is used");
    assert_eq!(item.link, "https://x.com/a/status/1");
    assert_eq!(item.folder_ids, [folder]);
    assert_eq!(library.tags.len(), 1);
    let post = item.source_post.as_ref().unwrap();
    assert_eq!((post.account.as_str(), post.caption.as_str(), post.posted_at), ("a", "hello\nworld", Some(1000)));
    assert_eq!(fixture.app.search("hello").unwrap().len(), 1);
}

#[test]
fn wrong_token_web_origins_other_hosts_and_bad_files_are_refused() {
    let mut fixture = Fixture::new("refuse");
    let good = ("authorization", "Bearer secret-token");
    let (status, _) = fixture.call("GET", "/v1/status", &[("authorization", "Bearer secret-tokeN")], Vec::new());
    assert_eq!(status, 401);
    let (status, _) = fixture.call("GET", "/v1/status", &[], Vec::new());
    assert_eq!(status, 401);
    let (status, _) = fixture.call("GET", "/v1/status", &[good, ("origin", "https://evil.example")], Vec::new());
    assert_eq!(status, 403);
    let (status, _) = fixture.call("GET", "/v1/status", &[good, ("host", "evil.example")], Vec::new());
    assert_eq!(status, 403);
    let (status, answer) = fixture.save(r#"{"file_name":"notes.txt"}"#, b"just text");
    assert_eq!(status, 422, "{answer}");
    let (status, _) = fixture.save("not json", b"x");
    assert_eq!(status, 400);
    assert!(fixture.app.library().items.is_empty());

    fixture.server.set_token("new-token".into());
    let (status, _) = fixture.call("GET", "/v1/status", &[good], Vec::new());
    assert_eq!(status, 401, "the old code stops working");
}
