//! Moving to another storage and downloading before a disconnect, against a local S3 server.

#[path = "../../storage/tests/support/mod.rs"]
mod support;

use std::{
    path::PathBuf,
    sync::atomic::AtomicUsize,
    time::{Duration, Instant},
};

use hyve_app::{App, R2Config, sample};
use hyve_platform::Paths;
use support::MockServer;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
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

fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(30), "timed out: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_move_copies_everything_switches_and_keeps_the_old_files_until_asked() {
    let root = Folder(std::env::temp_dir().join(format!("hyve-app-{}-move", std::process::id())));
    std::fs::create_dir_all(&root.0).unwrap();
    let (old, new) = (MockServer::start(), MockServer::start());
    let mut app = App::open(Paths::new(root.0.join("data"))).unwrap();
    sample::populate(&mut app, 3, 64).unwrap();
    app.connect_r2(&config(&old)).unwrap();
    let storage = app.storage();
    wait("upload", || storage.usage().unwrap().pending_uploads == 0);

    // One file is only in the old storage.
    let key = app.library().items.values().next().unwrap().storage_key();
    let content = std::fs::read(storage.local_path(&key)).unwrap();
    std::fs::remove_file(storage.local_path(&key)).unwrap();
    assert_eq!(app.cloud_only().total(), 1);
    assert!(app.plan_move(&config(&old), &[]).is_err(), "the same place is refused");

    // A storage that refuses leaves the old one in use.
    new.state.lock().unwrap().fail_with = Some(403);
    let done = AtomicUsize::new(0);
    assert!(app.plan_move(&config(&new), &[]).unwrap().run(&done).is_err());
    assert_eq!(app.r2_config().unwrap().unwrap().endpoint, old.endpoint);
    new.state.lock().unwrap().fail_with = None;

    let old_objects = old.state.lock().unwrap().objects.len();
    let copied = app.plan_move(&config(&new), &[]).unwrap().run(&done).unwrap();
    assert!(app.finish_move(&config(&new), &copied).unwrap());
    assert_eq!(app.r2_config().unwrap().unwrap().endpoint, new.endpoint);
    assert_eq!(new.state.lock().unwrap().objects[&format!("bucket/desktop-test/{key}")], content);
    assert_eq!(old.state.lock().unwrap().objects.len(), old_objects, "nothing is deleted by the move");

    app.plan_delete_old().unwrap().run(&done).unwrap();
    app.forget_old_storage().unwrap();
    assert!(old.state.lock().unwrap().objects.keys().all(|name| !name.ends_with(&key)));
    assert!(app.old_storage().unwrap().is_none());

    app.cloud_only().run(&done).unwrap();
    assert_eq!(app.cloud_only().total(), 0);
    app.disconnect_r2().unwrap();
    assert_eq!(std::fs::read(storage.local_path(&key)).unwrap(), content);
}

#[test]
#[ignore = "needs HYVE_R2_TEST_ENV and the network"]
fn a_real_move_between_two_test_folders() {
    let file = std::env::var_os("HYVE_R2_TEST_ENV").expect("HYVE_R2_TEST_ENV");
    let mut from = hyve_app::read_r2_env_file(file.as_ref()).expect("storage values");
    from.prefix = "desktop-test/move-from/".into();
    let mut to = from.clone();
    to.prefix = "desktop-test/move-to/".into();
    let root = Folder(std::env::temp_dir().join(format!("hyve-app-{}-real-move", std::process::id())));
    std::fs::create_dir_all(&root.0).unwrap();
    let mut app = App::open(Paths::new(root.0.join("data"))).unwrap();
    sample::populate(&mut app, 2, 64).unwrap();
    app.connect_r2(&from).unwrap();
    let storage = app.storage();
    wait("upload", || storage.usage().unwrap().pending_uploads == 0);

    let done = AtomicUsize::new(0);
    let copied = app.plan_move(&to, &[]).unwrap().run(&done).expect("copy and check");
    assert!(app.finish_move(&to, &copied).unwrap());
    let new = storage.remote().expect("new storage");
    assert!(copied.iter().all(|key| new.exists(key).unwrap()), "the new folder has every file");
    app.plan_delete_old().unwrap().run(&done).expect("delete the old files");
    app.forget_old_storage().unwrap();

    let old = hyve_app::check_r2(&from).unwrap();
    for key in &copied {
        assert!(!hyve_storage::ObjectStore::exists(&old, key).unwrap(), "{key} left behind");
        new.delete(key).expect("clean up the new folder");
    }
    app.disconnect_r2().unwrap();
}
