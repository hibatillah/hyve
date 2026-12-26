#![cfg(windows)]

use hyve_platform::credentials;

#[test]
fn a_secret_round_trips_through_credential_manager_and_can_be_removed() {
    let target = format!("Hyve/unit-test-{}", std::process::id());
    assert_eq!(credentials::read(&target).unwrap(), None);
    credentials::write(&target, "first").unwrap();
    credentials::write(&target, "{\"second\":\"é\"}").unwrap();
    assert_eq!(credentials::read(&target).unwrap().as_deref(), Some("{\"second\":\"é\"}"));
    credentials::delete(&target).unwrap();
    assert_eq!(credentials::read(&target).unwrap(), None);
    credentials::delete(&target).unwrap();
}
