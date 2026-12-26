//! Against the real R2 bucket, under `desktop-test/` only. Run on purpose:
//! `HYVE_R2_TEST_ENV=<env file> HYVE_R2_TEST_VIDEO=<mp4> cargo test -p hyve-desktop --test real_r2 -- --ignored`

mod common;

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use common::Screen;
use gpui_kit::{TestAppContext, point, px, test::TestWindowExt};
use hyve_app::{App, R2Config, Source};
use hyve_core::MediaKind;
use hyve_platform::Paths;

/// Removes what the test put in the bucket and the test credential, even after a failure.
struct Cleanup {
    paths: PathBuf,
    keys: Vec<String>,
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        let Ok(mut app) = App::open(Paths::new(self.paths.clone())) else { return };
        if let Some(remote) = app.storage().remote() {
            for key in &self.keys {
                let deleted = remote.delete(key);
                println!("cleanup {key}: {}", if deleted.is_ok() { "deleted" } else { "FAILED" });
            }
        }
        let _ = app.disconnect_r2();
    }
}

fn wait(what: &str, limit: u64, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(limit), "timed out: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
    println!("{what}: {:.1}s", start.elapsed().as_secs_f32());
}

fn config() -> R2Config {
    let file = std::env::var_os("HYVE_R2_TEST_ENV").expect("HYVE_R2_TEST_ENV");
    let mut config = hyve_app::read_r2_env_file(file.as_ref()).expect("R2 values");
    config.prefix = "desktop-test/".into();
    config
}

#[gpui_kit::test]
#[ignore = "needs the real R2 keys and network"]
fn files_go_to_r2_survive_a_restart_and_video_streams_with_seeking(cx: &mut TestAppContext) {
    let config = config();
    let video = PathBuf::from(std::env::var_os("HYVE_R2_TEST_VIDEO").expect("HYVE_R2_TEST_VIDEO"));
    let screen = Screen::with_library(cx, 0, |app| {
        hyve_app::check_r2(&config).expect("R2 accepts the keys");
        app.connect_r2(&config).expect("connect");
    });
    let data = screen.folder.0.join("data");
    let mut cleanup = Cleanup { paths: data.clone(), keys: Vec::new() };
    let picture = screen.folder.0.join("picture.png");
    // A new seed each run, so an object left by an earlier run cannot satisfy this one.
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    hyve_media::write_sample(&picture, seed, 600).expect("sample");
    screen.update(cx, |hyve, window, cx| {
        hyve.import_paths(vec![picture.clone(), video.clone()], Default::default(), window, cx);
    });
    screen.settle(cx);
    let items = screen
        .read(cx, |hyve| hyve.order().iter().map(|id| hyve.app().item(*id).cloned().unwrap()).collect::<Vec<_>>());
    assert_eq!(items.len(), 2);
    cleanup.keys = items.iter().map(|item| item.storage_key()).collect();
    let movie = items.iter().find(|item| item.kind == MediaKind::Mp4).expect("video").clone();
    let still = items.iter().find(|item| item.kind != MediaKind::Mp4).expect("picture").clone();

    let storage = screen.read(cx, |hyve| hyve.app().storage());
    screen.update(cx, |hyve, _, _| hyve.app().sync_now());
    wait("upload", 600, || storage.usage().expect("usage").pending_uploads == 0);
    let remote = storage.remote().expect("remote");
    for key in &cleanup.keys {
        assert!(remote.exists(key).expect("head"), "{key} is in R2");
    }

    let original_picture = std::fs::read(storage.local_path(&still.storage_key())).expect("local picture");
    for key in &cleanup.keys {
        std::fs::remove_file(storage.local_path(key)).expect("drop the local copy");
    }

    // As after closing and opening Hyve: only the database and Credential Manager are left.
    let mut reopened = App::open(Paths::new(data.clone())).expect("reopen");
    assert!(reopened.sync_status().connected, "keys come from Credential Manager");
    assert!(matches!(reopened.source(movie.id).expect("source"), Source::Url(_)), "video streams");
    let fetched = reopened.storage().open(&still.storage_key()).expect("download");
    assert_eq!(std::fs::read(fetched).expect("fetched"), original_picture);
    let backup = reopened.back_up().expect("backup");
    let backup_key = format!("backups/{}", backup.file_name().unwrap().to_string_lossy());
    cleanup.keys.push(backup_key.clone());
    wait("database backup upload", 60, || remote.exists(&backup_key).expect("head"));
    drop(reopened);

    screen.act(cx, |window, cx| window.click(("tile", movie.id.0 as u64), cx));
    screen.press(cx, "space");
    let time = |cx: &mut TestAppContext| {
        screen.settle(cx);
        screen.read(cx, |hyve| hyve.video_time())
    };
    wait("first frame from R2", 60, || time(cx).is_some_and(|(_, length, picture)| picture && length > 50.0));
    wait("playback", 30, || time(cx).is_some_and(|(position, ..)| position > 0.5));
    let (start, end) = screen.act(cx, |window, _| {
        let track = window.find("video-track").bounds();
        let y = track.center().y;
        (point(track.left() + px(2.0), y), point(track.left() + track.size.width * 0.8, y))
    });
    screen.act(cx, |window, cx| window.drag(start, end, cx));
    wait("seek to 80 percent", 60, || {
        time(cx).is_some_and(|(position, length, picture)| picture && position > length * 0.81)
    });
    assert!(!storage.local_path(&movie.storage_key()).exists(), "the video was not downloaded to disk");
    screen.press(cx, "escape");
}
