//! The right sidebar: editing details, the palette, and many items at once.

mod common;

use common::Screen;
use gpui_kit::{TestAppContext, test::TestWindowExt};
use hyve_core::{Item, ItemId};

fn select_first(screen: &Screen, cx: &mut TestAppContext) -> ItemId {
    let first = screen.read(cx, |hyve| hyve.order()[0]);
    screen.act(cx, |window, cx| window.click(("tile", first.0 as u64), cx));
    first
}

fn item(screen: &Screen, cx: &mut TestAppContext, id: ItemId) -> Item {
    screen.read(cx, |hyve| hyve.app().item(id).cloned().expect("item"))
}

/// Focuses a field with its shortcut, types, and presses Enter.
fn type_into(screen: &Screen, cx: &mut TestAppContext, shortcut: &str, text: &str) {
    screen.press(cx, shortcut);
    screen.act(cx, |window, cx| window.input(text, cx));
    screen.press(cx, "enter");
}

#[gpui_kit::test]
fn name_tag_and_note_are_edited_in_place_and_undone(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 4);
    let id = select_first(&screen, cx);
    let before = item(&screen, cx, id);

    type_into(&screen, cx, "f2", "Renamed");
    assert_eq!(item(&screen, cx, id).name, "Renamed");
    screen.press(cx, "ctrl-z");
    assert_eq!(item(&screen, cx, id).name, before.name);

    type_into(&screen, cx, "t", "fresh tag");
    assert_eq!(item(&screen, cx, id).tag_ids.len(), before.tag_ids.len() + 1);
    screen.press(cx, "ctrl-z");
    assert_eq!(item(&screen, cx, id).tag_ids, before.tag_ids);

    screen.press(cx, "n");
    screen.act(cx, |window, cx| window.input("a note", cx));
    // Leaving the field saves it.
    screen.act(cx, |window, cx| window.click(("tile", id.0 as u64), cx));
    screen.settle(cx);
    assert_eq!(item(&screen, cx, id).note, "a note");
}

#[gpui_kit::test]
fn a_swatch_filters_on_click_and_copies_on_right_click(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 12);
    let id = select_first(&screen, cx);
    let hex = item(&screen, cx, id).colors[0].rgb.to_hex();

    screen.act(cx, |window, cx| window.right_click(("swatch", 0u64), cx));
    let copied = screen.act(cx, |_, cx| cx.read_from_clipboard().and_then(|clipboard| clipboard.text()));
    assert_eq!(copied.as_deref(), Some(hex.as_str()));
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 12, "right click does not filter");

    screen.act(cx, |window, cx| window.click(("swatch", 0u64), cx));
    let shown = screen.read(cx, |hyve| hyve.order().to_vec());
    assert!(shown.contains(&id) && shown.len() < 12, "{}", shown.len());
}

#[gpui_kit::test]
fn many_items_share_their_tags_and_totals(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 6);
    screen.press(cx, "ctrl-a");
    type_into(&screen, cx, "t", "shared");
    let tagged = screen.read(cx, |hyve| {
        let library = hyve.app().library();
        let tag = library.tags.iter().find(|tag| tag.name == "shared").expect("tag").id;
        library.items.values().filter(|item| item.tag_ids.contains(&tag)).count()
    });
    assert_eq!(tagged, 6);
    screen.press(cx, "ctrl-z");
    let left = screen.read(cx, |hyve| {
        let library = hyve.app().library();
        let shared = library.tags.iter().find(|tag| tag.name == "shared").map(|tag| tag.id);
        library.items.values().filter(|item| shared.is_some_and(|tag| item.tag_ids.contains(&tag))).count()
    });
    assert_eq!(left, 0, "one undo for the whole selection");
}

#[gpui_kit::test]
fn a_tall_picture_stays_inside_its_preview(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 16);
    let tall = screen.read(cx, |hyve| {
        let is_tall = |id: &ItemId| hyve.app().item(*id).is_some_and(|item| item.height > item.width);
        hyve.order().iter().copied().find(is_tall).expect("a portrait sample")
    });
    screen.act(cx, |window, cx| window.click(("tile", tall.0 as u64), cx));
    screen.settle(cx);
    let (preview, picture) = screen
        .act(cx, |window, _| (window.find("inspector-preview").bounds(), window.find("inspector-picture").bounds()));
    assert!(picture.size.height <= preview.size.height, "picture {picture:?} leaves {preview:?}");
}

#[gpui_kit::test]
fn a_tall_picture_stays_inside_its_grid_cell(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 16);
    screen.press(cx, "alt-1");
    // Tiles glide to the grid; a frame advances the springs by the time since the one before.
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        screen.settle(cx);
    }
    let tall = screen.read(cx, |hyve| {
        let is_tall = |id: &ItemId| hyve.app().item(*id).is_some_and(|item| item.height > item.width);
        hyve.order().iter().copied().find(is_tall).expect("a portrait sample")
    });
    let picture = screen.act(cx, |window, _| window.find(("picture", tall.0 as u64)).bounds());
    assert!(picture.size.height <= picture.size.width, "picture {picture:?} leaves its square cell");
}
