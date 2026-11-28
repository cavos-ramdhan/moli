use moli_renderer_v8::test_support::{PageVmFixture, ScriptVmFixture};

#[test]
fn standalone_fixture_runs_script_and_closes() {
    let mut fixture = ScriptVmFixture::new_html("<p id='ready'>ready</p>").unwrap();

    assert_eq!(
        fixture
            .eval_json("document.querySelector('#ready').textContent")
            .unwrap(),
        "ready"
    );
    fixture.close().unwrap();
}

#[test]
fn page_fixture_uses_native_markdown_surface_and_closes() {
    let mut fixture = PageVmFixture::new_html_at(
        "https://example.test/article",
        "<!doctype html><html><body><article>Before</article></body></html>",
    )
    .unwrap();

    fixture
        .eval_json("document.querySelector('article').textContent = 'After'")
        .unwrap();
    assert_eq!(fixture.render_markdown(false).unwrap(), "After");

    fixture.close().unwrap();
}

#[test]
fn fixture_cleanup_is_scoped_to_its_owned_document_isolate() {
    let first = ScriptVmFixture::new_html("<p>first</p>").unwrap();
    let second = PageVmFixture::new_html_at(
        "https://example.test/second",
        "<!doctype html><html><body><p>second</p></body></html>",
    )
    .unwrap();

    let first_close = first.close();
    let second_close = second.close();

    assert!(
        first_close.is_ok(),
        "first fixture cleanup must ignore another fixture's live isolate: {first_close:?}"
    );
    assert!(
        second_close.is_ok(),
        "second fixture cleanup must verify only its owned isolate: {second_close:?}"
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
fn statement_evaluation_uses_the_native_script_path() {
    let mut fixture = ScriptVmFixture::new_html("<p></p>").unwrap();

    fixture
        .eval_undefined("globalThis.__statement_result = 40 + 2;")
        .unwrap();
    assert_eq!(
        fixture
            .eval_json("String(globalThis.__statement_result)")
            .unwrap(),
        "42"
    );

    fixture.close().unwrap();
}

#[test]
fn child_realm_materialization_stays_opaque() {
    let mut fixture = ScriptVmFixture::new_html("<iframe></iframe>").unwrap();

    fixture
        .eval_json("String(document.querySelector('iframe').contentWindow !== null)")
        .unwrap();
    fixture
        .materialize_single_child_default_realm("facade child realm")
        .unwrap();
    assert_eq!(
        fixture
            .eval_json("document.querySelector('iframe').contentWindow.document.readyState")
            .unwrap(),
        "complete"
    );

    fixture.close().unwrap();
}

#[test]
fn close_rejects_a_pending_resource_request() {
    let mut fixture = ScriptVmFixture::new_html("<p></p>").unwrap();
    fixture
        .eval_undefined("void fetch('https://pending-request.invalid/never')")
        .unwrap();

    let error = fixture
        .close()
        .expect_err("pending resource work must prevent successful cleanup");
    assert_eq!(
        error.to_string(),
        "renderer fixture retained 1 pending resource request(s)"
    );
}

#[test]
fn close_rejects_an_unfinished_storage_mutation_subscription() {
    let mut fixture = ScriptVmFixture::new_html("<p></p>").unwrap();
    fixture.begin_local_storage_mutation_subscription();

    let error = fixture
        .close()
        .expect_err("unfinished storage observation must prevent successful cleanup");
    assert_eq!(
        error.to_string(),
        "renderer fixture retained an unfinished storage mutation subscription"
    );
}

#[test]
fn finished_storage_mutation_subscription_allows_cleanup() {
    let mut fixture = ScriptVmFixture::new_html("<p></p>").unwrap();
    fixture.begin_local_storage_mutation_subscription();
    fixture.finish_storage_mutation_subscription();

    fixture.close().unwrap();
}

#[test]
fn facade_fields_stay_private() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/private_fields.rs");
}
