mod support;

use std::{fs, path::PathBuf, sync::Arc};

use hyve_storage::{R2Config, R2Store, Source, Storage};
use support::MockServer;

fn scratch(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("hyve-storage-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).unwrap();
    directory
}

fn config(server: &MockServer) -> R2Config {
    R2Config {
        endpoint: server.endpoint.clone(),
        region: "auto".into(),
        bucket: "bucket".into(),
        access_key_id: "id".into(),
        secret_access_key: "secret".into(),
        prefix: "desktop-test/".into(),
    }
}

fn source_file(directory: &std::path::Path, name: &str, content: &[u8]) -> PathBuf {
    let path = directory.join(name);
    fs::write(&path, content).unwrap();
    path
}

#[test]
fn without_a_remote_the_local_folder_keeps_and_returns_files() {
    let root = scratch("local");
    let storage = Storage::new(&root.join("originals")).unwrap();
    let file = source_file(&root, "a.png", b"picture");
    storage.add("originals/abc.png", &file).unwrap();
    assert_eq!(fs::read(storage.open("originals/abc.png").unwrap()).unwrap(), b"picture");
    assert!(matches!(storage.source("originals/abc.png").unwrap(), Source::File(_)));
    assert_eq!(storage.process_pending().unwrap(), 0);
    assert_eq!(storage.trim_cache(0).unwrap(), 0, "the only copy is never evicted");
    storage.delete("originals/abc.png").unwrap();
    assert!(storage.open("originals/abc.png").is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn uploads_wait_in_the_queue_until_the_remote_answers() {
    let server = MockServer::start();
    let root = scratch("queue");
    let file = source_file(&root, "a.png", b"picture");
    let remote = Arc::new(R2Store::new(&config(&server)).unwrap());
    {
        let storage = Storage::new(&root.join("originals")).unwrap();
        storage.set_remote(Some(remote.clone()));
        storage.add("originals/abc.png", &file).unwrap();
        server.state.lock().unwrap().fail_with = Some(500);
        assert!(storage.process_pending().is_err());
        assert_eq!(storage.usage().unwrap().pending_uploads, 1);
    }
    // A new instance, as after a restart, still knows what to upload.
    server.state.lock().unwrap().fail_with = None;
    let storage = Storage::new(&root.join("originals")).unwrap();
    storage.set_remote(Some(remote));
    assert_eq!(storage.process_pending().unwrap(), 1);
    assert_eq!(storage.usage().unwrap().pending_uploads, 0);
    assert_eq!(server.state.lock().unwrap().objects["bucket/desktop-test/originals/abc.png"], b"picture");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn evicted_files_stream_or_download_again() {
    let server = MockServer::start();
    let root = scratch("cache");
    let file = source_file(&root, "v.mp4", &[7u8; 5000]);
    let storage = Storage::new(&root.join("originals")).unwrap();
    storage.set_remote(Some(Arc::new(R2Store::new(&config(&server)).unwrap())));
    storage.add("originals/v.mp4", &file).unwrap();
    assert_eq!(storage.trim_cache(0).unwrap(), 0, "a file still waiting for upload stays");
    storage.process_pending().unwrap();
    assert_eq!(storage.trim_cache(0).unwrap(), 5000);
    assert!(!storage.local_path("originals/v.mp4").exists());

    let Source::Url(url) = storage.source("originals/v.mp4").unwrap() else { panic!("expected a URL") };
    let mut response = ureq::get(url.as_str()).header("range", "bytes=10-19").call().unwrap();
    assert_eq!(response.status(), 206);
    assert_eq!(response.body_mut().read_to_vec().unwrap().len(), 10);

    assert_eq!(fs::read(storage.open("originals/v.mp4").unwrap()).unwrap().len(), 5000);
    storage.delete("originals/v.mp4").unwrap();
    storage.process_pending().unwrap();
    assert!(server.state.lock().unwrap().objects.is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_failed_remote_delete_is_retried_later() {
    let server = MockServer::start();
    let root = scratch("delete");
    let file = source_file(&root, "a.png", b"x");
    let storage = Storage::new(&root.join("originals")).unwrap();
    storage.set_remote(Some(Arc::new(R2Store::new(&config(&server)).unwrap())));
    storage.add("originals/a.png", &file).unwrap();
    storage.process_pending().unwrap();
    server.state.lock().unwrap().fail_with = Some(503);
    storage.delete("originals/a.png").unwrap();
    assert!(storage.process_pending().is_err());
    server.state.lock().unwrap().fail_with = None;
    assert_eq!(storage.process_pending().unwrap(), 1);
    assert!(server.state.lock().unwrap().objects.is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rejected_keys_give_a_clear_error_without_urls_or_secrets() {
    let server = MockServer::start();
    server.state.lock().unwrap().fail_with = Some(403);
    let store = R2Store::new(&config(&server)).unwrap();
    let message = store.check().unwrap_err().to_string();
    assert!(message.contains("403"));
    assert!(!message.contains("X-Amz") && !message.contains("secret"));
}

#[test]
fn keys_cannot_leave_the_folder() {
    let root = scratch("keys");
    let storage = Storage::new(&root.join("originals")).unwrap();
    for key in ["../x", "a/../b", "/abs", "a\\b", "C:x", ""] {
        assert!(storage.open(key).is_err(), "{key}");
    }
    fs::remove_dir_all(root).unwrap();
}
