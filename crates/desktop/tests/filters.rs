//! Search and the filter bar.

mod common;

use common::Screen;
use gpui_kit::{
    ExternalPaths, FileDropEvent, PlatformInput, TestAppContext, component::color_picker::ColorPickerEvent, hsla,
    test::TestWindowExt,
};

#[gpui_kit::test]
async fn a_picture_dropped_on_search_shows_similar_colors(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 24);
    let target = screen.read(cx, |hyve| hyve.app().item(hyve.order()[0]).cloned().expect("item"));
    let original = screen.read(cx, |hyve| hyve.app().storage().local_path(&target.storage_key()));
    let position = screen.act(cx, |window, cx| {
        let position = window.find("search-box").bounds().center();
        let paths = ExternalPaths([original].into_iter().collect());
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Entered { position, paths }), cx);
        position
    });
    screen.act(cx, |window, cx| {
        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Submit { position }), cx);
    });
    screen.wait(cx, |hyve| hyve.order().len() < 24).await;
    screen.settle(cx);
    assert_eq!(screen.read(cx, |hyve| hyve.order()[0]), target.id, "the same colors rank first");

    screen.act(cx, |window, cx| window.click(("chip", 0u64), cx));
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 24, "removing the chip ends the search");
}

#[gpui_kit::test]
fn chips_come_from_the_filter_bar_and_clear_all_removes_them(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 12);
    let tag = screen.read(cx, |hyve| hyve.app().library().tags[0].id);
    screen.act(cx, |window, cx| window.click(("tag", tag.0 as u64), cx));
    screen.press(cx, "ctrl-2");
    let id = screen.read(cx, |hyve| hyve.order()[0]);
    screen.act(cx, |window, cx| window.click(("tile", id.0 as u64), cx));
    screen.act(cx, |window, cx| window.click(("swatch", 0u64), cx));
    assert!(screen.read(cx, |hyve| hyve.order().len()) < 12);
    assert!(screen.act(cx, |window, _| window.try_find(("chip", 0u64)).is_some()));
    screen.act(cx, |window, cx| window.click("clear-filters", cx));
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 12);
}

#[gpui_kit::test]
fn a_new_pick_replaces_the_color_the_picker_set_before(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 12);
    let picker = screen.read(cx, |hyve| hyve.color_picker().clone());
    for hue in [0.0, 0.6] {
        picker.update(cx, |_, cx| cx.emit(ColorPickerEvent::Change(Some(hsla(hue, 0.8, 0.5, 1.0)))));
        screen.settle(cx);
    }
    assert!(screen.act(cx, |window, _| window.try_find(("chip", 0u64)).is_some()));
    assert!(screen.act(cx, |window, _| window.try_find(("chip", 1u64)).is_none()), "one picked color");
}

#[gpui_kit::test]
fn a_rating_given_in_the_menu_can_be_filtered(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 12);
    let id = screen.read(cx, |hyve| hyve.order()[0]);
    screen.act(cx, |window, cx| window.right_click(("tile", id.0 as u64), cx));
    screen.act(cx, |window, cx| window.click(("menu-star", 3u64), cx));
    assert_eq!(screen.read(cx, |hyve| hyve.app().item(id).map(|item| item.rating)), Some(3));

    screen.press(cx, "ctrl-shift-f");
    screen.act(cx, |window, cx| window.click(("filter", 3u64), cx));
    // Rows run from 5 stars down to "Not rated".
    screen.act(cx, |window, cx| window.click(("menu-entry", 2u64), cx));
    assert_eq!(screen.read(cx, |hyve| hyve.order().to_vec()), vec![id]);
}
