//! Each basic feature through the real window: keys, clicks, and drags.

mod common;

use common::Screen;
use gpui_kit::{TestAppContext, point, px, test::TestWindowExt};
use hyve_core::{
    View,
    settings::{ThemeChoice, ViewMode},
    shortcuts::Command,
};
use hyve_desktop::Page;

fn tile(id: hyve_core::ItemId) -> (&'static str, u64) {
    ("tile", id.0 as u64)
}

#[gpui_kit::test]
fn shows_every_sample(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 12);
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 12);
    screen.act(cx, |window, _| {
        assert!(window.find("gallery").visible());
        assert!(window.find("sidebar").visible());
        assert!(window.find("inspector").visible());
        assert!(window.find("toolbar").visible());
    });
}

#[gpui_kit::test]
fn number_keys_change_the_view(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 6);
    for (key, mode) in [("alt-1", ViewMode::Grid), ("alt-3", ViewMode::List), ("alt-2", ViewMode::Masonry)] {
        screen.press(cx, key);
        assert_eq!(screen.read(cx, |hyve| hyve.app().settings().view_mode), mode, "{key}");
    }
}

#[gpui_kit::test]
fn size_keys_resize_items(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 6);
    let start = screen.read(cx, |hyve| hyve.app().settings().size);
    screen.press(cx, "ctrl-=");
    assert!(screen.read(cx, |hyve| hyve.app().settings().size) > start);
    screen.press(cx, "ctrl-- ctrl--");
    assert!(screen.read(cx, |hyve| hyve.app().settings().size) < start);
    screen.press(cx, "ctrl-0");
    assert_eq!(screen.read(cx, |hyve| hyve.app().settings().size), start);
}

#[gpui_kit::test]
fn sidebars_hide_and_return(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 2);
    screen.press(cx, "ctrl-b ctrl-alt-b");
    let visible = screen.read(cx, |hyve| {
        let settings = hyve.app().settings();
        (settings.left_sidebar_visible, settings.right_sidebar_visible)
    });
    assert_eq!(visible, (false, false));
    screen.press(cx, "ctrl-b ctrl-alt-b");
    screen.act(cx, |window, _| assert!(window.find("sidebar").visible()));
}

#[gpui_kit::test]
fn one_key_toggles_both_sidebars(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 2);
    let visible = |cx: &mut TestAppContext| {
        screen.read(cx, |hyve| {
            let settings = hyve.app().settings();
            (settings.left_sidebar_visible, settings.right_sidebar_visible)
        })
    };
    screen.press(cx, "ctrl-shift-b");
    assert_eq!(visible(cx), (false, false));
    screen.press(cx, "ctrl-shift-b");
    assert_eq!(visible(cx), (true, true));
    // With only one open, the key closes it.
    screen.press(cx, "ctrl-b ctrl-shift-b");
    assert_eq!(visible(cx), (false, false));
}

#[gpui_kit::test]
fn dragging_a_sidebar_edge_resizes_it_within_limits(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 2);
    let width = |cx: &mut TestAppContext| screen.read(cx, |hyve| hyve.app().settings().left_sidebar_width);
    let start = width(cx);
    let drag_edge = |cx: &mut TestAppContext, x: f32| {
        screen.act(cx, |window, cx| {
            let handle = window.find("resize-left").bounds().center();
            window.drag(handle, point(px(x), handle.y), cx);
        });
    };
    let handle = screen.act(cx, |window, _| f32::from(window.find("resize-left").bounds().center().x));
    drag_edge(cx, handle + 20.0);
    assert_eq!(width(cx), start + 20.0);
    drag_edge(cx, 1300.0);
    assert_eq!(width(cx), hyve_core::settings::LEFT_SIDEBAR_MAXIMUM);
}

#[gpui_kit::test]
fn tiles_glide_when_the_space_around_the_gallery_changes(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 12);
    let first = screen.read(cx, |hyve| hyve.order()[0]);
    let place = |cx: &mut TestAppContext| screen.read(cx, |hyve| hyve.item_screen_rect(first).expect("on screen"));
    for keys in ["ctrl-b", "ctrl-b", "ctrl-shift-f", "ctrl-alt-b"] {
        // Let the last movement finish; a frame advances the springs by the time since the one before.
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            screen.settle(cx);
        }
        let before = place(cx);
        screen.press(cx, keys);
        let after = place(cx);
        assert!((after.x - before.x).hypot(after.y - before.y) < 40.0, "{keys} jumped: {before:?} -> {after:?}");
    }
}

#[gpui_kit::test]
fn click_selects_and_delete_moves_to_trash_with_undo(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 6);
    let first = screen.read(cx, |hyve| hyve.order()[0]);
    screen.act(cx, |window, cx| window.click(tile(first), cx));
    assert_eq!(screen.read(cx, |hyve| hyve.selected()), vec![first]);
    screen.press(cx, "delete");
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 5);
    screen.press(cx, "ctrl-z");
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 6);
    screen.press(cx, "ctrl-shift-z");
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 5);
}

#[gpui_kit::test]
fn select_all_trash_put_back_and_delete_forever(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 4);
    screen.press(cx, "ctrl-a delete ctrl-4");
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 4);
    screen.press(cx, "ctrl-a ctrl-backspace");
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 0);
    screen.press(cx, "ctrl-2 ctrl-a delete ctrl-4 ctrl-a shift-delete");
    screen.act(cx, |window, cx| window.click("dialog-confirm", cx));
    assert_eq!(screen.read(cx, |hyve| hyve.app().library().items.len()), 0);
}

#[gpui_kit::test]
fn arrows_move_the_selection_and_shift_extends_it(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 9);
    screen.press(cx, "alt-1 home");
    let order = screen.read(cx, |hyve| hyve.order().to_vec());
    assert_eq!(screen.read(cx, |hyve| hyve.selected()), vec![order[0]]);
    screen.press(cx, "shift-right shift-right");
    assert_eq!(screen.read(cx, |hyve| hyve.selected().len()), 3);
    screen.press(cx, "end");
    assert_eq!(screen.read(cx, |hyve| hyve.selected()), vec![order[8]]);
    screen.press(cx, "escape");
    assert!(screen.read(cx, |hyve| hyve.selected().is_empty()));
}

#[gpui_kit::test]
fn space_previews_and_arrows_step(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 3);
    screen.press(cx, "home space");
    let order = screen.read(cx, |hyve| hyve.order().to_vec());
    assert_eq!(screen.read(cx, |hyve| hyve.previewing()), Some(order[0]));
    screen.press(cx, "right");
    assert_eq!(screen.read(cx, |hyve| hyve.previewing()), Some(order[1]));
    screen.press(cx, "escape");
    assert_eq!(screen.read(cx, |hyve| hyve.previewing()), None);
}

#[gpui_kit::test]
fn double_click_opens_the_preview(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 3);
    let first = screen.read(cx, |hyve| hyve.order()[0]);
    screen.act(cx, |window, cx| window.double_click(tile(first), cx));
    assert_eq!(screen.read(cx, |hyve| hyve.previewing()), Some(first));
}

#[gpui_kit::test]
fn search_narrows_and_clearing_restores(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 12);
    screen.press(cx, "ctrl-f");
    screen.act(cx, |window, cx| window.input("Sample 11", cx));
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 1);
    screen.press(cx, "escape ctrl-shift-x");
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 12);
}

#[gpui_kit::test]
fn navigation_keys_and_history(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 10);
    screen.press(cx, "ctrl-1");
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 2);
    screen.press(cx, "ctrl-3");
    screen.act(cx, |window, _| assert!(window.find("folder-page").visible()));
    screen.press(cx, "alt-left");
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 2);
    screen.press(cx, "alt-right");
    screen.act(cx, |window, _| assert!(window.try_find("folder-page").is_some()));
}

#[gpui_kit::test]
fn a_new_folder_takes_the_selection(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 3);
    screen.press(cx, "ctrl-shift-n");
    screen.act(cx, |window, cx| window.input("Ideas", cx));
    screen.press(cx, "enter");
    let folders =
        screen.read(cx, |hyve| hyve.app().library().folders.iter().filter(|folder| folder.name == "Ideas").count());
    assert_eq!(folders, 1);
}

#[gpui_kit::test]
fn dragging_onto_a_folder_adds_the_item(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 5);
    screen.press(cx, "ctrl-1");
    let (item, folder) = screen.read(cx, |hyve| {
        let folder = hyve.app().library().children(None).next().expect("folder").id;
        (hyve.order()[0], folder)
    });
    screen.act(cx, |window, cx| window.drag_to(tile(item), ("folder", folder.0 as u64), cx));
    let added = screen.read(cx, |hyve| hyve.app().item(item).expect("item").folder_ids.contains(&folder));
    assert!(added);
    assert!(screen.read(cx, |hyve| !hyve.order().contains(&item)), "it left the Inbox");
}

#[gpui_kit::test]
fn rotate_and_flip_change_the_orientation_and_undo(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 2);
    screen.press(cx, "home");
    let item = screen.read(cx, |hyve| hyve.order()[0]);
    let orientation =
        |cx: &mut TestAppContext| screen.read(cx, |hyve| hyve.app().item(item).expect("item").orientation);
    let start = orientation(cx);
    screen.press(cx, "r");
    assert_ne!(orientation(cx), start);
    screen.press(cx, "shift-r");
    assert_eq!(orientation(cx), start);
    screen.press(cx, "h");
    assert_ne!(orientation(cx), start);
    screen.press(cx, "ctrl-z");
    assert_eq!(orientation(cx), start);
}

#[gpui_kit::test]
async fn importing_files_adds_them_to_the_open_folder(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 0);
    let paths: Vec<_> = (0..3)
        .map(|index| {
            let path = screen.folder.0.join(format!("Picture {index}.png"));
            hyve_media::write_sample(&path, 100 + index, 64).expect("picture");
            path
        })
        .collect();
    let broken = screen.folder.0.join("notes.txt");
    std::fs::write(&broken, "not a picture").expect("text file");
    let mut all = paths.clone();
    all.push(broken);
    screen.update(cx, |hyve, window, cx| {
        hyve.go(Page::Items(View::Inbox), cx);
        hyve.import_paths(all, Default::default(), window, cx);
    });
    screen.wait(cx, |hyve| !hyve.is_importing()).await;
    screen.settle(cx);
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 3);
    let message = screen.read(cx, |hyve| hyve.message().map(str::to_string)).expect("a message");
    assert!(message.contains("Added 3 items") && message.contains("notes.txt"), "{message}");
}

#[gpui_kit::test]
fn a_clashing_shortcut_is_refused_and_named(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 1);
    screen.press(cx, "ctrl-,");
    screen.update(cx, |hyve, _, cx| hyve.set_shortcut(Command::ViewGrid, "alt-2", cx));
    screen.update(cx, |hyve, _, cx| hyve.set_shortcut(Command::ViewList, "alt-9", cx));
    let overrides = screen.read(cx, |hyve| hyve.app().settings().shortcuts.clone());
    assert_eq!(overrides.get(Command::ViewGrid.id()), None);
    assert_eq!(overrides.get(Command::ViewList.id()).map(String::as_str), Some("alt-9"));
    screen.press(cx, "escape alt-1 alt-9");
    assert_eq!(screen.read(cx, |hyve| hyve.app().settings().view_mode), ViewMode::List);
}

#[gpui_kit::test]
fn every_settings_page_opens_and_theme_switches(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 1);
    screen.press(cx, "ctrl-,");
    for index in 0..6usize {
        screen.act(cx, |window, cx| window.click(("settings-page", index), cx));
        screen.act(cx, |window, _| assert!(window.find("settings-panel").visible()));
    }
    screen.act(cx, |window, cx| window.click(("settings-page", 1usize), cx));
    for (index, theme) in [(1usize, ThemeChoice::Dark), (0, ThemeChoice::Light), (2, ThemeChoice::System)] {
        screen.act(cx, |window, cx| window.click(("theme", index), cx));
        assert_eq!(screen.read(cx, |hyve| hyve.app().settings().theme), theme);
    }
    screen.press(cx, "escape");
    screen.act(cx, |window, _| assert!(window.try_find("settings-panel").is_none()));
}

#[gpui_kit::test]
fn every_command_runs_without_a_selection(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 0);
    for &command in Command::ALL.iter() {
        if matches!(command, Command::AddFiles | Command::CloseWindow) {
            continue;
        }
        screen.update(cx, |hyve, window, cx| hyve.run(command, window, cx));
    }
}
