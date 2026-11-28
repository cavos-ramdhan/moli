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
fn script_vm_fixture_drives_layout_publication_without_exposing_runtime_state() {
    let mut fixture = ScriptVmFixture::new_html_at(
        "https://layout-facade.test/",
        "<style>#box { width: 37px }</style><div id='box'></div>",
    )
    .unwrap();

    fixture.publish_layout().unwrap();
    assert_eq!(
        fixture
            .eval_json("document.querySelector('#box').offsetWidth")
            .unwrap(),
        "37"
    );
    fixture
        .eval_undefined("document.querySelector('#box').style.width = '41px'")
        .unwrap();
    fixture.refresh_layout().unwrap();
    assert_eq!(
        fixture
            .eval_json("document.querySelector('#box').offsetWidth")
            .unwrap(),
        "41"
    );
    assert_eq!(
        fixture
            .eval_with_layout_publications(
                "(function* () { document.querySelector('#box').style.width = '43px'; yield; return document.querySelector('#box').offsetWidth; })()",
            )
            .unwrap(),
        "43"
    );
    fixture.close().unwrap();
}

#[test]
fn script_vm_fixture_applies_response_csp_through_string_policies() {
    let mut fixture = ScriptVmFixture::new_html_at(
        "https://csp-facade.test/",
        "<!doctype html><html><body></body></html>",
    )
    .unwrap();
    fixture.set_response_content_security_policies(&["script-src 'none'".to_owned()]);

    assert_eq!(
        fixture
            .eval_json(
                "(() => { try { eval('1'); return 'allowed'; } catch (error) { return error.name; } })()",
            )
            .unwrap(),
        "EvalError"
    );
    fixture.close().unwrap();
}

#[test]
fn script_vm_fixture_observes_pending_navigation_without_exposing_owner_state() {
    let mut fixture = ScriptVmFixture::new_html_at(
        "https://navigation-facade.test/start",
        "<!doctype html><html><body></body></html>",
    )
    .unwrap();

    fixture
        .eval_undefined("location.href = '/next?value=1'")
        .unwrap();
    assert_eq!(
        fixture.take_pending_location_navigation_url().as_deref(),
        Some("https://navigation-facade.test/next?value=1")
    );
    assert_eq!(fixture.take_pending_location_navigation_url(), None);
    fixture.close().unwrap();
}

#[cfg(feature = "devtools")]
#[test]
fn script_vm_fixture_dispatches_the_native_dialog_escape_sequence() {
    let mut fixture = ScriptVmFixture::new_html_at(
        "https://dialog-facade.test/",
        "<!doctype html><html><body><dialog id='dialog'></dialog></body></html>",
    )
    .unwrap();
    fixture
        .eval_undefined("document.querySelector('#dialog').showModal()")
        .unwrap();

    fixture.press_dialog_escape().unwrap();
    assert_eq!(
        fixture
            .eval_json("String(document.querySelector('#dialog').open)")
            .unwrap(),
        "false"
    );
    fixture.close().unwrap();
}

#[test]
fn script_vm_fixture_owns_process_locale_and_timezone_overrides() {
    let mut fixture = ScriptVmFixture::new_html_at(
        "https://environment-facade.test/",
        "<!doctype html><html><body></body></html>",
    )
    .unwrap();

    fixture.set_process_locale(Some("fr_FR")).unwrap();
    fixture.set_process_timezone(Some("Europe/Paris")).unwrap();
    assert_eq!(
        fixture
            .eval_json(
                "JSON.stringify([new Intl.NumberFormat().resolvedOptions().locale, new Intl.DateTimeFormat().resolvedOptions().timeZone, new Date('2024-01-01T00:00:00Z').getTimezoneOffset()])",
            )
            .unwrap(),
        r#"["fr-FR","Europe/Paris",-60]"#
    );

    fixture.set_process_locale(None).unwrap();
    fixture.set_process_timezone(None).unwrap();
    fixture.close().unwrap();
}

#[test]
fn facade_fields_stay_private() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/private_fields.rs");
}
