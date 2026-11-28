use super::*;

#[test]
fn text_codec_runtime_preserves_streaming_bom_and_fatal_errors() {
    let mut vm = new_storage_test_vm("https://text-codec-runtime.test/");
    let source = format!(
        "({}).then(result => globalThis.__textCodecRuntimeResult = result, error => globalThis.__textCodecRuntimeResult = {{ error: String(error) }});",
        include_str!("../../../../tests/fixtures/text-codec-runtime.js"),
    );
    vm.eval(&source).expect("queue shared text codec probe");
    assert_eq!(
        vm.eval("JSON.stringify(__textCodecRuntimeResult)").unwrap(),
        r#"{"split":"€","utf8":"hé","legacy":"太平洋","bomKept":true,"fatal":["TypeError","TypeError"]}"#,
    );
}

#[test]
fn webidl_required_nullable_dictionary_rejects_undefined_member() {
    let vm = new_storage_test_vm("https://webidl-dictionary-nullable-required.test/");
    let context_ptr: *const v8::Global<v8::Context> =
        &vm.current_main_world().unwrap().context as *const _;

    vm.renderer_document_isolate
        .with_entered_renderer_document_isolate(move |isolate| {
            let scope = std::pin::pin!(v8::HandleScope::new(isolate));
            let scope = &mut scope.init();
            let context = unsafe { v8::Local::new(scope, &*context_ptr) };
            let scope = &mut v8::ContextScope::new(scope, context);
            let absent = NullableRequiredDictionaryAbsentProbe {}
                .bind(scope)
                .expect("absent dictionary probe declaration should bind");
            let absent_error = crate::webidl::parse_dictionary_object::<
                NullableRequiredDictionaryProbe,
            >(scope, absent)
            .expect_err("absent required nullable member should be rejected");
            assert_eq!(
                absent_error.to_string(),
                "NullableRequiredDictionaryProbe: value is required"
            );

            let explicit_undefined = NullableRequiredDictionaryValueProbe {
                value: v8::undefined(scope).into(),
            }
            .bind(scope)
            .expect("undefined value probe should bind");
            let undefined_error = crate::webidl::parse_dictionary_object::<
                NullableRequiredDictionaryProbe,
            >(scope, explicit_undefined)
            .expect_err("undefined required nullable member should be rejected");
            assert_eq!(
                undefined_error.to_string(),
                "NullableRequiredDictionaryProbe: value is required"
            );

            let explicit_null = NullableRequiredDictionaryValueProbe {
                value: v8::null(scope).into(),
            }
            .bind(scope)
            .expect("null value probe should bind");
            let parsed_null = crate::webidl::parse_dictionary_object::<
                NullableRequiredDictionaryProbe,
            >(scope, explicit_null)
            .expect("null required nullable member should parse as null");
            assert_eq!(parsed_null.value, None);

            let value = v8::String::new(scope, "ok").expect("test value should allocate");
            let explicit_string = NullableRequiredDictionaryValueProbe {
                value: value.into(),
            }
            .bind(scope)
            .expect("string value probe should bind");
            let parsed_string = crate::webidl::parse_dictionary_object::<
                NullableRequiredDictionaryProbe,
            >(scope, explicit_string)
            .expect("present required nullable member should parse");
            assert_eq!(parsed_string.value, Some("ok".to_owned()));
            Ok(())
        })
        .expect("nullable required dictionary probe should parse");
}

#[test]
fn text_decoder_stream_uses_private_endpoints_and_owned_codec_state() {
    let mut vm = new_storage_test_vm("https://text-decoder-state.test/");
    vm.eval(include_str!(
        "../../../../tests/fixtures/text-decoder-state.js"
    ))
    .expect("text decoder state contract should load");
    vm.eval("runTextDecoderStateContract().then(result => globalThis.__textDecoderStateResults = result)")
        .expect("text decoder state contract should execute");
    let facts: serde_json::Value = serde_json::from_str(
        &vm.eval("JSON.stringify(__textDecoderStateResults)")
            .expect("text decoder state results should serialize"),
    )
    .expect("text decoder state results should be valid JSON");
    let checks = facts["checks"].as_array().expect("state checks");
    let failures = checks
        .iter()
        .filter(|check| check["passed"] != true)
        .collect::<Vec<_>>();
    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(checks.len(), 20);
}

#[test]
fn text_decoder_stream_validates_buffer_sources_at_transform_time() {
    let mut vm = new_storage_test_vm("https://decoder-stream-buffer-source.test/");
    vm.eval(include_str!(
        "../../../../tests/fixtures/decoder-stream-buffer-source.js"
    ))
    .expect("decoder stream buffer source contract should load");
    vm.eval("runDecoderStreamSourceContract().then(result => globalThis.__decoderStreamSourceResults = result)")
        .expect("decoder stream buffer source contract should execute");
    let facts: serde_json::Value = serde_json::from_str(
        &vm.eval("JSON.stringify(__decoderStreamSourceResults)")
            .expect("decoder stream buffer source results should serialize"),
    )
    .expect("decoder stream buffer source results should be valid JSON");
    let checks = facts["checks"].as_array().expect("buffer source checks");
    let failures = checks
        .iter()
        .filter(|check| check["passed"] != true)
        .collect::<Vec<_>>();
    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(checks.len(), 64);
}

#[test]
fn text_decoder_snapshots_input_after_options_conversion() {
    let mut vm = new_storage_test_vm("https://text-decoder-input-snapshot.test/");
    vm.eval(include_str!(
        "../../../../tests/fixtures/text-decoder-input-snapshot.js"
    ))
    .expect("text decoder input snapshot contract should load");
    vm.eval("runTextDecoderInputSnapshotContract().then(result => globalThis.__textDecoderInputSnapshotResults = result)")
        .expect("text decoder input snapshot contract should execute");
    let facts: serde_json::Value = serde_json::from_str(
        &vm.eval("JSON.stringify(__textDecoderInputSnapshotResults)")
            .expect("text decoder input snapshot results should serialize"),
    )
    .expect("text decoder input snapshot results should be valid JSON");
    let checks = facts["checks"].as_array().expect("input snapshot checks");
    let failures = checks
        .iter()
        .filter(|check| check["passed"] != true)
        .collect::<Vec<_>>();
    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(checks.len(), 33);
}

#[test]
fn text_decoder_constructors_follow_encoding_label_whitespace_rules() {
    let mut vm = new_storage_test_vm("https://text-decoder-labels.test/");
    vm.eval(include_str!(
        "../../../../tests/fixtures/text-decoder-labels.js"
    ))
    .expect("TextDecoder label fixture should execute");
    let facts: serde_json::Value = serde_json::from_str(
        &vm.eval("JSON.stringify(__textDecoderLabelResults)")
            .expect("TextDecoder label results should serialize"),
    )
    .expect("TextDecoder label results should be valid JSON");
    let checks = facts["checks"].as_array().expect("label checks");
    let failures = checks
        .iter()
        .filter(|check| check["passed"] != true)
        .collect::<Vec<_>>();
    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(checks.len(), 512);
}

#[test]
fn text_encoder_stream_preserves_utf16_chunk_boundaries() {
    let mut vm = new_storage_test_vm("https://text-encoder-boundaries.test/");
    vm.eval(include_str!(
        "../../../../tests/fixtures/text-encoder-boundaries.js"
    ))
    .expect("text encoder boundary contract should load");
    vm.eval("runTextEncoderBoundaryContract().then(result => globalThis.__textEncoderBoundaryResults = result)")
        .expect("text encoder boundary contract should execute");
    let facts: serde_json::Value = serde_json::from_str(
        &vm.eval("JSON.stringify(__textEncoderBoundaryResults)")
            .expect("text encoder boundary results should serialize"),
    )
    .expect("text encoder boundary results should be valid JSON");
    let checks = facts["checks"].as_array().expect("boundary checks");
    let failures = checks
        .iter()
        .filter(|check| check["passed"] != true)
        .collect::<Vec<_>>();
    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(checks.len(), 49);
}
