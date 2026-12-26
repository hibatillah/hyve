//! The image preview: zoom, pan, rotate, and flip, with the file left as it was.

mod common;

use common::Screen;
use gpui_kit::{PlatformInput, ScrollDelta, ScrollEvent, TestAppContext, point, px, test::TestWindowExt};
use hyve_ui::motion;

#[gpui_kit::test]
fn zoom_pan_rotate_and_flip_never_touch_the_file(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 3);
    let id = screen.read(cx, |hyve| hyve.order()[0]);
    let path = screen.read(cx, |hyve| hyve.app().storage().local_path(&hyve.app().item(id).unwrap().storage_key()));
    let original = std::fs::read(&path).expect("stored file");
    screen.press(cx, "home space");
    // The opening animation runs on the real clock.
    std::thread::sleep(motion::PREVIEW * 2);
    screen.settle(cx);
    let picture = |cx: &mut TestAppContext| screen.act(cx, |window, _| window.find("preview-picture").bounds());

    let fitted = picture(cx);
    screen.press(cx, "=");
    let zoomed = picture(cx);
    assert!(zoomed.size.width > fitted.size.width, "zoom in");

    let from = zoomed.center();
    screen.act(cx, |window, cx| window.drag(from, point(from.x + px(60.0), from.y), cx));
    assert!(picture(cx).origin.x > zoomed.origin.x, "pan");

    screen.press(cx, "0");
    assert_eq!(picture(cx), fitted, "fit to screen");

    screen.press(cx, "r");
    let turned = picture(cx);
    let ratio = |bounds: gpui_kit::Bounds<gpui_kit::Pixels>| bounds.size.width / bounds.size.height;
    assert!((ratio(turned) * ratio(fitted) - 1.0).abs() < 0.01, "a quarter turn swaps the sides");
    screen.press(cx, "h v");
    let orientation = screen.read(cx, |hyve| hyve.app().item(id).unwrap().orientation);
    assert!(!orientation.is_identity());
    assert_eq!(std::fs::read(&path).expect("stored file"), original, "the original stays");

    screen.press(cx, "0");
    let before = picture(cx);
    screen.act(cx, |window, cx| {
        let position = window.find("preview-picture").bounds().center();
        let delta = ScrollDelta::Lines(point(0.0, 3.0));
        window.dispatch_event(PlatformInput::Scroll(ScrollEvent { position, delta, ..Default::default() }), cx);
    });
    assert!(picture(cx).size.width > before.size.width, "the wheel zooms");

    screen.act(cx, |window, cx| {
        let corner = point(px(8.0), window.viewport_size().height - px(8.0));
        window.drag(corner, corner, cx);
    });
    std::thread::sleep(motion::PREVIEW * 2);
    screen.settle(cx);
    assert_eq!(screen.read(cx, |hyve| hyve.previewing()), None, "a click beside the picture closes");
}
