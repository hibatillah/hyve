//! Dragging items onto the sidebar: tags, closed folders, and undo.

mod common;

use std::time::Duration;

use common::Screen;
use gpui_kit::{
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, PlatformInput, TestAppContext, point, px,
    test::TestWindowExt,
};
use hyve_core::{ItemId, View};
use hyve_desktop::Page;

fn tile(id: ItemId) -> (&'static str, u64) {
    ("tile", id.0 as u64)
}

#[gpui_kit::test]
fn dropping_on_a_tag_tags_the_item_and_ctrl_z_takes_it_back(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 6);
    let (item, tag) = screen.read(cx, |hyve| {
        let library = hyve.app().library();
        let tag = library.tags[0].id;
        let item = hyve.order().iter().copied().find(|id| !library.items[id].tag_ids.contains(&tag));
        (item.expect("an untagged item"), tag)
    });
    let tagged = |cx: &mut TestAppContext| screen.read(cx, |hyve| hyve.app().item(item).unwrap().tag_ids.clone());
    screen.act(cx, |window, cx| window.drag_to(tile(item), ("tag", tag.0 as u64), cx));
    assert!(tagged(cx).contains(&tag));
    screen.press(cx, "ctrl-z");
    assert!(!tagged(cx).contains(&tag));
}

#[gpui_kit::test]
fn a_closed_folder_opens_while_a_drag_rests_on_it(cx: &mut TestAppContext) {
    let mut folders = None;
    let screen = Screen::with_library(cx, 4, |app| {
        let parent = app.library().children(None).next().expect("folder").id;
        let (child, change) = app.create_folder("Inside", Some(parent)).expect("subfolder");
        app.commit(change);
        folders = Some((parent, child));
    });
    let (parent, child) = folders.expect("prepared");
    screen.update(cx, |hyve, _, cx| hyve.go(Page::Items(View::All), cx));
    let row = ("folder", child.0 as u64);
    let chevron = ("chevron", parent.0 as u64);
    // Close the parent if it starts open.
    if screen.act(cx, |window, _| window.try_find(row).is_some()) {
        screen.act(cx, |window, cx| window.click(chevron, cx));
    }
    assert!(screen.act(cx, |window, _| window.try_find(row).is_none()), "closed");

    let item = screen.read(cx, |hyve| hyve.order()[0]);
    let (from, over) = screen.act(cx, |window, _| {
        let from = window.find(tile(item)).bounds().center();
        (from, window.find(("folder", parent.0 as u64)).bounds().center())
    });
    screen.act(cx, |window, cx| {
        let down = MouseDownEvent { position: from, button: MouseButton::Left, click_count: 1, ..Default::default() };
        window.dispatch_event(PlatformInput::MouseDown(down), cx);
    });
    for position in [point(from.x - px(30.0), from.y), over, point(over.x + px(1.0), over.y)] {
        screen.act(cx, |window, cx| {
            let pressed_button = Some(MouseButton::Left);
            let moved = MouseMoveEvent { position, pressed_button, modifiers: Modifiers::default() };
            window.dispatch_event(PlatformInput::MouseMove(moved), cx);
        });
    }
    assert!(screen.act(cx, |window, _| window.try_find(row).is_none()), "not at once");
    cx.executor().advance_clock(Duration::from_secs(1));
    screen.settle(cx);
    assert!(screen.act(cx, |window, _| window.try_find(row).is_some()), "opened");
}
