use super::new_html_fixture;

#[test]
fn payload_events_derive_required_and_optional_native_payloads_before_state() {
    let mut vm = new_html_fixture();
    vm.eval_json(&format!("globalThis.payloadFixtureResult='pending'; ({}).then(value=>payloadFixtureResult=value,error=>payloadFixtureResult=String(error.stack||error));", include_str!("fixtures/payload-event-dictionary.js"))).unwrap();
    vm.eval_json("0").unwrap();
    assert_eq!(
        vm.eval_json("String(payloadFixtureResult)").unwrap(),
        "true"
    );
    vm.close().unwrap();
}
