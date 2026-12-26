//! One test per row of the plan's drop destination table, with files dropped onto the window.

mod common;

use std::path::PathBuf;

use common::Screen;
use gpui_kit::{ExternalPaths, FileDropEvent, PlatformInput, TestAppContext, test::TestWindowExt};
use hyve_core::{Item, View};
use hyve_desktop::Page;

/// A picture that no sample uses.
fn picture(screen: &Screen, seed: u64) -> PathBuf {
    let path = screen.folder.0.join(format!("dropped-{seed}.png"));
    hyve_media::write_sample(&path, seed, 64).expect("sample");
    path
}

/// Drags files from outside onto an element and lets go, as separate events like Windows sends them.
async fn drop_on(screen: &Screen, cx: &mut TestAppContext, target: &'static str, paths: Vec<PathBuf>) {
    let position = screen.act(cx, |window, cx| {
        let position = window.find(target).bounds().center();
        let paths = ExternalPaths(paths.into_iter().collect());
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Entered { position, paths }), cx);
        position
    });
    screen.act(cx, |window, cx| {
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Pending { position }), cx);
    });
    screen.act(cx, |window, cx| {
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Submit { position }), cx);
    });
    screen.wait(cx, |hyve| !hyve.is_importing()).await;
    screen.settle(cx);
}

fn go(screen: &Screen, cx: &mut TestAppContext, view: View) {
    screen.update(cx, |hyve, _, cx| hyve.go(Page::Items(view), cx));
}

/// The dropped item, found by its name.
fn dropped(screen: &Screen, cx: &mut TestAppContext, seed: u64) -> Option<Item> {
    let name = format!("dropped-{seed}");
    screen.read(cx, |hyve| hyve.app().library().items.values().find(|item| item.name == name).cloned())
}

fn message(screen: &Screen, cx: &mut TestAppContext) -> String {
    screen.read(cx, |hyve| hyve.message().unwrap_or_default().to_string())
}

#[gpui_kit::test]
async fn all_and_inbox_put_files_in_the_inbox(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 3);
    for (seed, view) in [(1001, View::All), (1002, View::Inbox)] {
        go(&screen, cx, view);
        drop_on(&screen, cx, "gallery", vec![picture(&screen, seed)]).await;
        let item = dropped(&screen, cx, seed).expect("added");
        assert!(item.folder_ids.is_empty() && item.tag_ids.is_empty());
        assert!(screen.read(cx, |hyve| hyve.order().contains(&item.id)));
        go(&screen, cx, View::All);
        assert!(screen.read(cx, |hyve| hyve.order().contains(&item.id)), "also listed in All");
    }
}

#[gpui_kit::test]
async fn an_open_folder_receives_the_files(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 8);
    let folder = screen.read(cx, |hyve| hyve.app().library().folders[0].id);
    go(&screen, cx, View::Folder(folder));
    drop_on(&screen, cx, "gallery", vec![picture(&screen, 1003)]).await;
    assert_eq!(dropped(&screen, cx, 1003).expect("added").folder_ids, vec![folder]);
}

#[gpui_kit::test]
async fn an_open_tag_tags_the_files(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 8);
    let tag = screen.read(cx, |hyve| hyve.app().library().tags[0].id);
    go(&screen, cx, View::Tag(tag));
    drop_on(&screen, cx, "gallery", vec![picture(&screen, 1004)]).await;
    let item = dropped(&screen, cx, 1004).expect("added");
    assert!(item.folder_ids.is_empty());
    assert_eq!(item.tag_ids, vec![tag]);
}

#[gpui_kit::test]
async fn filtered_results_say_where_a_hidden_item_went(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 8);
    let folder = screen.read(cx, |hyve| hyve.app().library().folders[0].id);
    go(&screen, cx, View::Folder(folder));
    screen.press(cx, "ctrl-f");
    screen.act(cx, |window, cx| window.input("sample", cx));

    drop_on(&screen, cx, "gallery", vec![picture(&screen, 1005)]).await;
    let item = dropped(&screen, cx, 1005).expect("added");
    assert_eq!(item.folder_ids, vec![folder]);
    let said = message(&screen, cx);
    assert!(said.contains("hidden by the current filter") && said.contains("Added 1 item to"), "{said}");

    // A file that does match the filter is on screen, so there is nothing to explain.
    let matching = screen.folder.0.join("sample-like.png");
    hyve_media::write_sample(&matching, 1006, 64).expect("sample");
    drop_on(&screen, cx, "gallery", vec![matching]).await;
    let said = message(&screen, cx);
    assert!(!said.contains("hidden"), "{said}");
}

#[gpui_kit::test]
async fn trash_refuses_files(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 3);
    go(&screen, cx, View::Trash);
    drop_on(&screen, cx, "gallery", vec![picture(&screen, 1007)]).await;
    assert!(dropped(&screen, cx, 1007).is_none());
    assert_eq!(message(&screen, cx), "Items cannot be added to Trash");
}

#[gpui_kit::test]
async fn the_same_content_is_kept_once_and_gains_the_new_folder(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 8);
    let folder = screen.read(cx, |hyve| hyve.app().library().folders[0].id);
    let file = picture(&screen, 1008);
    drop_on(&screen, cx, "gallery", vec![file.clone()]).await;
    let count = screen.read(cx, |hyve| hyve.app().library().items.len());
    go(&screen, cx, View::Folder(folder));
    drop_on(&screen, cx, "gallery", vec![file]).await;
    assert_eq!(screen.read(cx, |hyve| hyve.app().library().items.len()), count);
    assert_eq!(dropped(&screen, cx, 1008).expect("kept").folder_ids, vec![folder]);
}

#[gpui_kit::test]
async fn files_can_be_dropped_on_the_sidebar(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 8);
    let folder = screen.read(cx, |hyve| hyve.app().library().folders[0].id);
    go(&screen, cx, View::Folder(folder));
    drop_on(&screen, cx, "nav-inbox", vec![picture(&screen, 1009)]).await;
    assert!(dropped(&screen, cx, 1009).expect("added").folder_ids.is_empty());
}

#[gpui_kit::test]
async fn ctrl_v_uses_the_same_destination(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 8);
    let folder = screen.read(cx, |hyve| hyve.app().library().folders[0].id);
    go(&screen, cx, View::Folder(folder));
    let bytes = std::fs::read(picture(&screen, 1010)).expect("bytes");
    let image = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, bytes);
    screen.act(cx, |_, cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_image(&image)));
    screen.press(cx, "ctrl-v");
    screen.wait(cx, |hyve| !hyve.is_importing()).await;
    let pasted = screen
        .read(cx, |hyve| hyve.app().library().items.values().find(|item| item.name.starts_with("Pasted")).cloned());
    assert_eq!(pasted.expect("pasted").folder_ids, vec![folder]);
}
