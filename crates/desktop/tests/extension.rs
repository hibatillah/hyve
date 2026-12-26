//! A save from the browser shows up in the open window.

mod common;

use std::{thread, time::Duration};

use common::Screen;
use gpui_kit::{TestAppContext, test::TestWindowExt};
use hyve_platform::credentials;

#[gpui_kit::test]
fn a_save_through_the_api_appears_and_uses_the_copied_code(cx: &mut TestAppContext) {
    let screen = Screen::new(cx, 2);
    let jobs = screen.update(cx, |hyve, _, cx| hyve.start_api(0, cx)).expect("listening");
    screen.press(cx, "ctrl-,");
    screen.act(cx, |window, cx| window.click("copy-pairing-code", cx));
    let token = cx.read_from_clipboard().and_then(|item| item.text()).expect("code");
    screen.press(cx, "escape");
    let port = screen.read(cx, |hyve| hyve.api_port()).expect("port");

    let picture = screen.folder.0.join("saved.png");
    hyve_media::write_sample(&picture, 99, 80).expect("sample");
    let body = [b"{\"file_name\":\"saved.png\"}\n".as_slice(), &std::fs::read(&picture).unwrap()].concat();
    let url = format!("http://127.0.0.1:{port}/v1/save");
    let authorization = format!("Bearer {token}");
    let client = thread::spawn(move || ureq::post(&url).header("authorization", &authorization).send(&body[..]));
    while !client.is_finished() {
        if let Ok(job) = jobs.try_recv() {
            screen.update(cx, |hyve, _, cx| hyve.handle_job(job, cx));
        }
        thread::sleep(Duration::from_millis(10));
    }
    screen.settle(cx);
    let target = credentials::target(credentials::PAIRING_TOKEN, &screen.folder.0.join("data"));
    credentials::delete(&target).expect("remove the test code");

    assert!(client.join().unwrap().is_ok());
    assert_eq!(screen.read(cx, |hyve| hyve.order().len()), 3);
    assert_eq!(screen.read(cx, |hyve| hyve.message().map(String::from)).as_deref(), Some("Saved from the browser"));
}
