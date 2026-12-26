//! Every settings page opens, and what it changes is kept after a restart.

mod common;
#[allow(dead_code)]
#[path = "../../storage/tests/support/mod.rs"]
mod support;

use common::Screen;
use gpui_kit::{TestAppContext, test::TestWindowExt};
use hyve_app::{App, R2Config};
use hyve_core::{
    settings::{DoubleClick, ThemeChoice},
    shortcuts::Command,
};
use hyve_platform::Paths;
use support::MockServer;

#[gpui_kit::test]
fn each_page_opens_and_choices_survive_a_restart(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 2);
    screen.press(cx, "ctrl-,");
    for page in 0..6u64 {
        screen.act(cx, |window, cx| window.click(("settings-page", page), cx));
        assert!(screen.act(cx, |window, _| window.try_find(("settings-body", page)).is_some()), "page {page}");
    }
    screen.act(cx, |window, cx| window.click(("settings-page", 0u64), cx));
    screen.act(cx, |window, cx| window.click(("double-click", 1u64), cx));
    screen.act(cx, |window, cx| window.click(("settings-page", 1u64), cx));
    screen.act(cx, |window, cx| window.click(("theme", 1u64), cx));
    screen.update(cx, |hyve, _, cx| hyve.set_shortcut(Command::Rename, "ctrl-r", cx));

    let reopened = App::open(Paths::new(screen.folder.0.join("data"))).expect("reopen");
    assert_eq!(reopened.settings().double_click, DoubleClick::DefaultApp);
    assert_eq!(reopened.settings().theme, ThemeChoice::Dark);
    assert_eq!(Command::Rename.key(&reopened.settings().shortcuts), Some("ctrl-r"));
}

#[gpui_kit::test]
fn a_taken_shortcut_is_refused_and_names_the_other_action(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 1);
    screen.press(cx, "ctrl-,");
    screen.act(cx, |window, cx| window.click(("settings-page", 3u64), cx));
    screen.update(cx, |hyve, _, cx| hyve.set_shortcut(Command::Rename, "delete", cx));
    let message = screen.read(cx, |hyve| hyve.shortcut_message().map(String::from)).expect("message");
    assert!(message.contains("Move to Trash"), "{message}");
    let overrides = screen.read(cx, |hyve| hyve.app().settings().shortcuts.clone());
    assert_eq!(Command::Rename.key(&overrides), Some("f2"));
}

#[gpui_kit::test]
fn searching_settings_finds_a_row_of_another_page(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 1);
    screen.press(cx, "ctrl-,");
    screen.act(cx, |window, cx| window.click("settings-search", cx));
    screen.press(cx, "c l o s e space b u t t o n");
    screen.act(cx, |window, cx| window.click(("close-button", 1u64), cx));
    assert!(screen.read(cx, |hyve| hyve.app().settings().close_to_tray));

    // Choosing a page ends the search.
    screen.act(cx, |window, cx| window.click(("settings-page", 1u64), cx));
    screen.act(cx, |window, cx| window.click(("interface-size", 3u64), cx));
    assert_eq!(screen.read(cx, |hyve| hyve.app().settings().interface_size), 125);
}

#[gpui_kit::test]
fn disconnecting_offers_to_download_what_is_only_in_the_storage(cx: &mut TestAppContext) {
    let server = MockServer::start();
    let config = R2Config {
        endpoint: server.endpoint.clone(),
        region: "auto".into(),
        bucket: "bucket".into(),
        access_key_id: "id".into(),
        secret_access_key: "secret".into(),
        prefix: "desktop-test/".into(),
    };
    let screen = Screen::with_library(cx, 2, |app| app.connect_r2(&config).expect("connect"));
    let storage = screen.read(cx, |hyve| hyve.app().storage());
    let start = std::time::Instant::now();
    while storage.usage().expect("usage").pending_uploads > 0 {
        assert!(start.elapsed().as_secs() < 30, "upload timed out");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let key = screen.read(cx, |hyve| hyve.app().library().items.values().next().unwrap().storage_key());
    std::fs::remove_file(storage.local_path(&key)).expect("drop the local copy");

    screen.press(cx, "ctrl-,");
    screen.act(cx, |window, cx| window.click(("settings-page", 4u64), cx));
    screen.act(cx, |window, cx| window.click("r2-disconnect", cx));
    screen.act(cx, |window, cx| window.click("r2-download", cx));
    screen.settle(cx);
    assert!(!screen.read(cx, |hyve| hyve.app().sync_status().connected));
    assert!(storage.local_path(&key).exists(), "downloaded before disconnecting");
}
