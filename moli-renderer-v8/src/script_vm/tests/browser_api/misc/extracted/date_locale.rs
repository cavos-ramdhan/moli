use super::*;

#[test]
fn date_locale_override_updates_reach_existing_main_child_and_isolated_realms() {
    let environment = moli_v8_platform::ProcessEnvironmentOwner::default();
    let mut vm = new_parsed_test_vm(
        "https://date-locale-shared-state.test/",
        "<!doctype html><html><body></body></html>",
    );
    vm.eval(
        r#"
const iframe = document.createElement("iframe");
iframe.srcdoc = "<!doctype html><html><body></body></html>";
document.body.appendChild(iframe);
"ready"
"#,
    )
    .expect("child Date/Intl realm setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();

    let child_context_id = vm
        .live_child_default_runtime_realm_inventory()
        .into_iter()
        .next()
        .expect("child Date/Intl realm should be materialized")
        .context_id;
    let top_isolated_context_id = vm
        .create_isolated_world("date-locale-shared-state", false)
        .expect("top isolated Date/Intl realm should be created");
    const PROBE: &str = r#"
[
  new Intl.DateTimeFormat().resolvedOptions().locale,
  new Intl.DateTimeFormat().resolvedOptions().timeZone,
  new Date(0).getHours()
].join("|")
"#;

    environment.set_locale(Some("fr-FR")).unwrap();
    environment.set_timezone(Some("Asia/Shanghai")).unwrap();
    assert_eq!(vm.eval(PROBE).unwrap(), "fr-FR|Asia/Shanghai|8");
    assert_eq!(
        vm.eval_in_child_default_context(child_context_id, PROBE)
            .unwrap(),
        "fr-FR|Asia/Shanghai|8"
    );
    assert_eq!(
        vm.eval_in_isolated_context(top_isolated_context_id, PROBE)
            .unwrap(),
        "fr-FR|Asia/Shanghai|8"
    );

    environment.set_locale(Some("en-US")).unwrap();
    environment.set_timezone(Some("America/New_York")).unwrap();
    assert_eq!(vm.eval(PROBE).unwrap(), "en-US|America/New_York|19");
    assert_eq!(
        vm.eval_in_child_default_context(child_context_id, PROBE)
            .unwrap(),
        "en-US|America/New_York|19"
    );
    assert_eq!(
        vm.eval_in_isolated_context(top_isolated_context_id, PROBE)
            .unwrap(),
        "en-US|America/New_York|19"
    );
}
