use super::*;

#[test]
fn device_event_payloads_preserve_webidl_conversions_native_brands_and_realms() {
    let mut vm = new_parsed_test_vm(
        "https://device-events.test/",
        "<!doctype html><body><iframe id=child></iframe></body>",
    );
    vm.eval(include_str!("device_events.js")).unwrap();
    assert_eq!(
        vm.eval("JSON.stringify(__deviceEventFailures)").unwrap(),
        "[]"
    );
}

#[test]
fn device_event_exposure_errors_use_the_callee_realm() {
    let mut vm = new_parsed_test_vm(
        "http://device-events.test/",
        "<!doctype html><body><iframe id=child></iframe></body>",
    );
    vm.eval(include_str!("device_event_realms.js")).unwrap();
    assert_eq!(
        vm.eval("JSON.stringify(__nodeReplacementResults.failures)")
            .unwrap(),
        "[]"
    );
}
