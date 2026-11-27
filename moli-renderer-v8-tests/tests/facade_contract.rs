use moli_renderer_v8::{JsRuntime, test_support::ScriptVmFixture};

#[test]
fn standalone_fixture_runs_script_and_closes() {
    let runtime = JsRuntime::initialize();
    let baseline = runtime.document_isolate_accounting_for_diagnostics();
    let mut fixture = ScriptVmFixture::new_html("<p id='ready'>ready</p>").unwrap();

    assert_eq!(
        runtime.document_isolate_accounting_for_diagnostics().live,
        baseline.live + 1
    );

    assert_eq!(
        fixture
            .eval_json("document.querySelector('#ready').textContent")
            .unwrap(),
        "ready"
    );
    fixture.close().unwrap();
    assert_eq!(
        runtime.document_isolate_accounting_for_diagnostics().live,
        baseline.live
    );
}

#[test]
fn facade_fields_stay_private() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/private_fields.rs");
}
