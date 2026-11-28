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
fn caller_selected_origin_supports_crypto_and_storage() {
    let mut fixture = ScriptVmFixture::new_html_at(
        "https://example.com/crypto",
        "<!doctype html><html><body></body></html>",
    )
    .unwrap();

    assert_eq!(
        fixture
            .eval_json(
                r#"
                localStorage.setItem("fixture-key", "fixture-value");
                JSON.stringify([
                  location.origin,
                  typeof crypto.subtle.digest,
                  localStorage.getItem("fixture-key")
                ])
                "#,
            )
            .unwrap(),
        r#"["https://example.com","function","fixture-value"]"#
    );

    fixture.close().unwrap();
}

#[test]
fn empty_document_fixture_preserves_native_dom_shape_and_closes() {
    let mut fixture =
        ScriptVmFixture::new_empty_document_at("https://detached.example/path").unwrap();

    assert_eq!(
        fixture
            .eval_json("JSON.stringify([location.href, document.documentElement, document.body])",)
            .unwrap(),
        r#"["https://detached.example/path",null,null]"#
    );

    fixture.close().unwrap();
}

#[test]
fn facade_fields_stay_private() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/private_fields.rs");
}
