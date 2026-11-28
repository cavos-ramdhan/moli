use moli_renderer_v8::test_support::ScriptVmFixture;

fn new_storage_test_vm(url: &str) -> ScriptVmFixture {
    ScriptVmFixture::new_empty_document_at(url).unwrap()
}

fn new_parsed_test_vm(url: &str, markup: &str) -> ScriptVmFixture {
    ScriptVmFixture::new_html_at(url, markup).unwrap()
}

mod attr_accessors {
    use super::*;

    #[test]
    fn attr_accessors_share_branded_prototypes_and_node_value_operations() {
        let mut vm = new_parsed_test_vm(
            "https://attr-accessors.test/",
            "<!doctype html><body><iframe id=child></iframe></body>",
        );
        vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/attr_accessors.js")).unwrap();
        assert_eq!(
            vm.eval_json("JSON.stringify(globalThis.__attrAccessorFailures)")
                .unwrap(),
            "[]"
        );

        vm.close().unwrap();
    }
}

mod attr_node_references {
    use super::*;

    #[test]
    fn attr_node_methods_use_native_identity_across_documents_and_realms() {
        let mut vm = new_parsed_test_vm(
            "https://attr-node-references.test/",
            "<!doctype html><body><iframe id=child></iframe></body>",
        );
        vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/attr_node_references.js")).unwrap();
        assert_eq!(
            vm.eval_json("JSON.stringify(globalThis.__attrNodeReferenceFailures)")
                .unwrap(),
            "[]"
        );

        vm.close().unwrap();
    }

    #[test]
    fn attr_node_references_preserve_removal_identity_attached_values_and_clone_realms() {
        let mut vm = new_parsed_test_vm(
            "https://attr-node-reference-regressions.test/",
            "<!doctype html><body><iframe id=child></iframe></body>",
        );
        let result = vm
            .eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/attr_node_reference_regressions.js"))
            .unwrap();
        assert_eq!(
            result,
            "true",
            "{}",
            vm.eval_json("JSON.stringify(globalThis.__attrReferenceRegressionFailures)")
                .unwrap()
        );

        vm.close().unwrap();
    }
}

mod browser_api_abort_controller_receivers {
    use super::*;

    #[test]
    fn abort_controller_receivers_use_native_brands_and_callee_realms() {
        let mut vm = new_parsed_test_vm(
            "https://abort-controller-receivers.test/",
            "<!doctype html><iframe id=child></iframe>",
        );
        let result = vm
            .eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/abort-controller-receivers.js"
            ))
            .expect("AbortController receiver matrix should complete");
        assert_eq!(
            result,
            "true",
            "{}",
            vm.eval_json("JSON.stringify(__uiEventResults.rows.filter(row => !row.passed))")
                .unwrap(),
        );

        vm.close().unwrap();
    }
}

mod browser_api_event_constructor_type {
    use super::*;

    #[test]
    fn event_constructors_preserve_dom_string_code_units_and_conversion_order() {
        let mut vm = new_parsed_test_vm(
            "https://event-constructor-type.test/",
            "<!doctype html><iframe id=child></iframe>",
        );
        let result = vm
            .eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/browser_api/event_constructor_type.js"))
            .expect("event constructors should preserve DOMString code units and conversion errors");
        assert_eq!(result, "true");

        vm.close().unwrap();
    }
}

mod browser_api_event_handlers {
    use super::*;

    #[test]
    fn added_window_and_dom_handler_properties_share_native_registration() {
        let mut vm = new_parsed_test_vm(
            "https://native-handler-surface.test/",
            "<body><iframe id=child></iframe></body>",
        );
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/browser_api/event_handlers/native_surface_split.js"))
                .unwrap(),
            "true"
        );

        vm.close().unwrap();
    }

    #[test]
    fn device_window_handler_properties_follow_secure_context_exposure() {
        for url in [
            "https://native-device-handler.test/",
            "http://native-device-handler.test/",
        ] {
            let mut vm = new_parsed_test_vm(url, "<body><iframe id=child></iframe></body>");
            assert_eq!(
                vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/browser_api/event_handlers/native_secure_split.js"))
                    .unwrap(),
                "true",
                "{url}"
            );

            vm.close().unwrap();
        }
    }

    #[test]
    fn pointer_raw_update_handler_properties_follow_secure_context_exposure() {
        for (url, secure_context) in [
            ("http://native-pointer-raw-update.test/", false),
            ("https://native-pointer-raw-update.test/", true),
            ("http://localhost/pointer-raw-update", true),
            ("http://127.0.0.1/pointer-raw-update", true),
        ] {
            let mut vm = new_parsed_test_vm(url, "<body><iframe id=child></iframe></body>");
            let script = format!(
                "{}({secure_context})",
                include_str!(
                    "script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/browser_api/event_handlers/pointer_raw_update_secure_split.js"
                )
            );
            assert_eq!(vm.eval_json(&script).unwrap(), "true", "{url}");

            vm.close().unwrap();
        }
    }
}

mod browser_api_event_target_prototype {
    use super::*;

    #[test]
    fn event_target_prototype_methods_preserve_native_state_and_realm_semantics() {
        let mut vm = new_parsed_test_vm(
            "https://event-target-prototype.test/",
            "<!doctype html><iframe id=child></iframe>",
        );
        let result = vm
            .eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/event-target-prototype.js"
            ))
            .expect("EventTarget prototype matrix should complete");
        assert_eq!(vm.eval_json("__uiEventResults.total").unwrap(), "158");
        assert_eq!(
            result,
            "true",
            "{}",
            vm.eval_json("JSON.stringify(__uiEventResults.rows.filter(row => !row.passed))")
                .unwrap(),
        );

        vm.close().unwrap();
    }
}

mod browser_api_events_selection_storage_event_classes_ranges_and_selection {
    use super::*;

    #[test]
    fn live_ranges_survive_initialization_of_child_and_sibling_realms() {
        let mut vm = new_storage_test_vm("https://range-realm-lifetime.test/");
        assert_eq!(
            vm.eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/range-realm-lifetime.js"
            ))
            .expect("new realms must preserve live ranges in existing documents"),
            ""
        );

        vm.close().unwrap();
    }
}

mod browser_api_events_selection_storage_event_dispatch_and_targets {
    use super::*;

    #[test]
    fn selection_endpoints_follow_associated_live_range_mutations() {
        let mut vm = new_storage_test_vm("https://selection-live-mutations.test/");
        assert_eq!(
            vm.eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/selection-live-range-mutations.js"
            ))
            .expect("Selection endpoints should follow their live Range"),
            ""
        );

        vm.close().unwrap();
    }

    #[test]
    fn selection_tracks_associated_range_document_across_realms() {
        let mut vm = new_storage_test_vm("https://selection-range-owner.test/");
        assert_eq!(
            vm.eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/selection-range-ownership.js"
            ))
            .expect("associated Range mutations should update their owning Selection"),
            ""
        );

        vm.close().unwrap();
    }
}

mod browser_api_events_selection_storage_postmessage_selection_and_errors {
    use super::*;

    #[test]
    fn selection_range_membership_uses_native_document_relationships() {
        let mut vm = new_storage_test_vm("https://selection-native-membership.test/");
        assert_eq!(
            vm.eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/selection-native-membership.js"
            ))
            .expect("selection membership should ignore author relationship properties"),
            ""
        );

        vm.close().unwrap();
    }
}

mod browser_api_insert_adjacent_element_conversion {
    use super::*;

    #[test]
    fn insert_adjacent_element_converts_interfaces_before_dom_validation() {
        let mut vm = new_parsed_test_vm(
            "https://adjacent-element-conversion.test/",
            "<!doctype html><body><iframe id=child></iframe></body>",
        );
        let count = vm
            .eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/insert-adjacent-element-conversion.js"
            ))
            .expect("insertAdjacentElement receiver and argument matrix");
        assert!(count.parse::<usize>().unwrap() > 1000);

        vm.close().unwrap();
    }
}

mod browser_api_legacy_event_init {
    use super::*;

    #[test]
    fn legacy_event_initializers_preserve_creation_state_and_convert_before_dispatch_guard() {
        let mut vm = new_parsed_test_vm(
            "https://legacy-event-init.test/",
            "<!doctype html><iframe id=child></iframe>",
        );
        let result = vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/browser_api/legacy_event_init.js")).expect(
            "legacy event initializers should preserve native Event state and WebIDL conversion",
        );
        assert_eq!(result, "true");

        vm.close().unwrap();
    }
}

mod browser_api_misc_extracted_fonts {
    use super::*;

    #[test]
    fn font_face_set_bindings_share_event_target_and_validate_native_receivers() {
        let mut vm = new_storage_test_vm("https://font-face-set-bindings.test/");
        vm.eval_json(&format!(
                r#"(async () => {{
                    {}
                    const frame = (document.body || document.documentElement || document)
                        .appendChild(document.createElement('iframe'));
                    const child = frame.contentWindow;
                    const getter = Object.getOwnPropertyDescriptor(Document.prototype, 'fonts').get;
                    const windowless = document.implementation.createHTMLDocument('');
                    const mainConstructor = Object.getOwnPropertyDescriptor(window, 'FontFaceSet');
                    const childConstructor = Object.getOwnPropertyDescriptor(child, 'FontFaceSet');
                    const mainPrototype = FontFaceSet.prototype;
                    const childPrototype = child.FontFaceSet.prototype;
                    const poison = {{configurable: true, get() {{ throw new Error('author constructor'); }}}};
                    let creation;
                    try {{
                        Object.defineProperty(window, 'FontFaceSet', poison);
                        Object.defineProperty(child, 'FontFaceSet', poison);
                        const childFonts = getter.call(child.document);
                        creation = [
                            Object.getPrototypeOf(document.fonts) === mainPrototype,
                            Object.getPrototypeOf(windowless.fonts) === mainPrototype,
                            Object.getPrototypeOf(childFonts) === childPrototype,
                            childFonts === child.document.fonts,
                        ];
                    }} finally {{
                        Object.defineProperty(window, 'FontFaceSet', mainConstructor);
                        Object.defineProperty(child, 'FontFaceSet', childConstructor);
                    }}
                    const main = await fontFaceSetBindingsProbe(window, document.fonts);
                    const other = await fontFaceSetBindingsProbe(child, child.document.fonts);
                    const parentSize = Object.getOwnPropertyDescriptor(FontFaceSet.prototype, 'size').get;
                    const childSize = Object.getOwnPropertyDescriptor(child.FontFaceSet.prototype, 'size').get;
                    const face = new FontFace('CrossRealm', 'url(unused.ttf)');
                    child.FontFaceSet.prototype.add.call(document.fonts, face);
                    FontFaceSet.prototype.add.call(child.document.fonts, face);
                    const crossRealm = [parentSize.call(child.document.fonts), childSize.call(document.fonts),
                        child.FontFaceSet.prototype.has.call(document.fonts, face)];
                    frame.remove();
                    let illegal = false;
                    try {{ new FontFaceSet([]); }} catch (error) {{ illegal = error instanceof TypeError; }}
                    return JSON.stringify({{main, other, crossRealm, illegal, creation}});
                }})().then(
                    result => globalThis.__fontFaceSetBindings = result,
                    error => globalThis.__fontFaceSetBindings = String(error.stack || error)
                )"#,
                include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/fontfaceset-bindings.js"),
            ))
            .expect("FontFaceSet binding probe should evaluate");
        let result = vm
            .eval_json("__fontFaceSetBindings")
            .expect("FontFaceSet binding probe should settle");
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        for realm in ["main", "other"] {
            assert_eq!(result[realm]["failures"], serde_json::json!([]), "{result}");
            assert_eq!(result[realm]["checks"], 221, "{result}");
        }
        assert_eq!(result["crossRealm"], serde_json::json!([1, 1, true]));
        assert_eq!(result["illegal"], true);
        assert_eq!(
            result["creation"],
            serde_json::json!([true, true, true, true])
        );

        vm.close().unwrap();
    }
}

mod browser_api_misc_extracted_navigator_devices {
    use super::*;

    #[test]
    fn media_capabilities_codec_colors_constrain_support_without_rejecting_the_dictionary() {
        let mut vm = new_storage_test_vm("https://media-capabilities-codec-color.test/");
        vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/browser_api/misc/extracted/media_capabilities_codec_color.js"))
            .unwrap();
        vm.eval_json("0").unwrap();
        assert_eq!(
            vm.eval_json("__mediaCapabilitiesCodecColorResult").unwrap(),
            "ok"
        );

        vm.close().unwrap();
    }

    #[test]
    fn media_capabilities_mime_rules_distinguish_containers_and_rtp_codecs() {
        let mut vm = new_storage_test_vm("https://media-capabilities-mime.test/");
        vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/browser_api/misc/extracted/media_capabilities_mime.js")).unwrap();
        vm.eval_json("0").unwrap();
        assert_eq!(vm.eval_json("__mediaCapabilitiesMimeResult").unwrap(), "ok");

        vm.close().unwrap();
    }

    #[test]
    fn media_capabilities_video_members_apply_to_the_declared_query_type() {
        let mut vm = new_storage_test_vm("https://media-capabilities-video-options.test/");
        vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/browser_api/misc/extracted/media_capabilities_video_options.js"))
            .unwrap();
        vm.eval_json("0").unwrap();
        assert_eq!(
            vm.eval_json("__mediaCapabilitiesVideoOptionsResult")
                .unwrap(),
            "ok"
        );

        vm.close().unwrap();
    }
}

mod browser_api_named_node_map_receivers {
    use super::*;

    #[test]
    fn named_node_map_receivers_validate_native_identity_before_attr_conversion() {
        let mut vm = new_parsed_test_vm(
            "https://named-node-map-receivers.test/",
            "<!doctype html><iframe id=child></iframe>",
        );
        let result = vm
            .eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/named-node-map-receivers.js"
            ))
            .expect("NamedNodeMap receiver matrix should complete");
        assert_eq!(vm.eval_json("__uiEventResults.total").unwrap(), "1058");
        assert_eq!(
            result,
            "true",
            "{}",
            vm.eval_json("JSON.stringify(__uiEventResults.rows.filter(row => !row.passed))")
                .unwrap(),
        );

        vm.close().unwrap();
    }
}

mod browser_api_node_tree_mutation_bindings {
    use super::*;

    #[test]
    fn node_tree_mutations_validate_arguments_before_hierarchy_across_realms() {
        let mut vm = new_parsed_test_vm(
            "https://node-tree-mutation-bindings.test/",
            "<!doctype html><iframe id=child></iframe>",
        );
        let result = vm
            .eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/node-tree-mutation-bindings.js"
            ))
            .expect("Node tree mutation matrix should complete");
        assert_eq!(vm.eval_json("__uiEventResults.total").unwrap(), "16045");
        assert_eq!(
            result,
            "true",
            "{}",
            vm.eval_json(
                "JSON.stringify(__uiEventResults.rows.filter(row => !row.passed).slice(0, 30))"
            )
            .unwrap(),
        );

        vm.close().unwrap();
    }

    #[test]
    fn rejected_node_tree_mutations_preserve_source_document_and_parent() {
        let mut vm = new_parsed_test_vm(
            "https://node-tree-mutation-atomicity.test/",
            "<!doctype html><iframe id=child></iframe>",
        );
        let result = vm
            .eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/node-tree-validation-atomicity.js"
            ))
            .expect("Rejected Node tree mutation matrix should complete");
        assert_eq!(vm.eval_json("__uiEventResults.total").unwrap(), "320");
        assert_eq!(
            result,
            "true",
            "{}",
            vm.eval_json(
                "JSON.stringify(__uiEventResults.rows.filter(row => !row.passed).slice(0, 30))"
            )
            .unwrap(),
        );

        vm.close().unwrap();
    }

    #[test]
    fn node_tree_mutations_preserve_author_properties_and_deep_native_identity() {
        let mut vm = new_parsed_test_vm(
            "https://node-tree-mutation-properties.test/",
            "<!doctype html><iframe id=child></iframe>",
        );
        let result = vm
            .eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/node-tree-author-properties.js"
            ))
            .expect("Node mutation property preservation matrix should complete");
        assert_eq!(vm.eval_json("__uiEventResults.total").unwrap(), "41");
        assert_eq!(
            result,
            "true",
            "{}",
            vm.eval_json("JSON.stringify(__uiEventResults.rows.filter(row => !row.passed))")
                .unwrap(),
        );

        vm.close().unwrap();
    }
}

mod browser_api_popup_hyperlinks {
    use super::*;

    #[test]
    fn windowless_synthetic_clicks_have_null_views_without_changing_event_realms() {
        let mut vm = new_storage_test_vm("https://windowless-click-view.test/");
        vm.eval_json("const root = document.documentElement || document.appendChild(document.createElement('html')); if (!document.body) root.appendChild(document.createElement('body')); document.body.innerHTML='<iframe id=child></iframe>'")
            .unwrap();
        assert_eq!(
            vm.eval_json(&format!("({})()", include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/browser_api/windowless_click_view.js")))
                .unwrap(),
            "[]"
        );

        vm.close().unwrap();
    }

    #[test]
    fn synthetic_clicks_match_pointer_identity_across_realms_and_adoption() {
        let mut vm = new_storage_test_vm("https://synthetic-click-realms.test/");
        vm.eval_json("const root = document.documentElement || document.appendChild(document.createElement('html')); if (!document.body) root.appendChild(document.createElement('body')); document.body.innerHTML='<iframe id=child></iframe>'")
            .unwrap();
        assert_eq!(
            vm.eval_json(&format!(
                "({})()",
                include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/browser_api/synthetic_click_realms.js")
            ))
            .unwrap(),
            "[]"
        );

        vm.close().unwrap();
    }
}

mod browser_api_range_bindings {
    use super::*;

    #[test]
    fn range_contextual_fragments_use_native_context_and_preserve_receiver_realm() {
        let mut vm = new_parsed_test_vm(
            "https://range-contextual-fragments.test/",
            "<!doctype html><iframe id=child></iframe>",
        );
        let result = vm
            .eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/range-contextual-fragment-native-context.js"
            ))
            .expect("Contextual fragment context matrix should complete");
        assert_eq!(vm.eval_json("__uiEventResults.total").unwrap(), "420");
        assert_eq!(
            result,
            "true",
            "{}",
            vm.eval_json("JSON.stringify(__uiEventResults.rows.filter(row => !row.passed))")
                .unwrap(),
        );

        vm.close().unwrap();
    }

    #[test]
    fn range_members_validate_native_receivers_before_argument_conversion() {
        let mut vm = new_parsed_test_vm(
            "https://range-native-receivers.test/",
            "<!doctype html><iframe id=child></iframe>",
        );
        let result = vm
            .eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/range-native-receivers.js"
            ))
            .expect("Range receiver matrix should complete");
        assert_eq!(vm.eval_json("__uiEventResults.total").unwrap(), "2380");
        assert_eq!(
            result,
            "true",
            "{}",
            vm.eval_json("JSON.stringify(__uiEventResults.rows.filter(row => !row.passed))")
                .unwrap(),
        );

        vm.close().unwrap();
    }

    #[test]
    fn range_arguments_use_webidl_interface_conversion_and_native_node_state() {
        let mut vm = new_parsed_test_vm(
            "https://range-native-arguments.test/",
            "<!doctype html><iframe id=child></iframe>",
        );
        let result = vm
            .eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/range-native-arguments.js"
            ))
            .expect("Range argument matrix should complete");
        assert_eq!(vm.eval_json("__uiEventResults.total").unwrap(), "2776");
        assert_eq!(
            result,
            "true",
            "{}",
            vm.eval_json("JSON.stringify(__uiEventResults.rows.filter(row => !row.passed))")
                .unwrap(),
        );

        vm.close().unwrap();
    }
}

mod browser_api_traversal_receivers {
    use super::*;

    #[test]
    fn traversal_receivers_preserve_native_state_across_realms_and_document_types() {
        let mut vm = new_parsed_test_vm(
            "https://traversal-receivers.test/",
            "<!doctype html><iframe id=child></iframe>",
        );
        let result = vm
            .eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/traversal-receivers.js"
            ))
            .expect("traversal receiver matrix should complete");
        assert_eq!(vm.eval_json("__uiEventResults.total").unwrap(), "1102");
        assert_eq!(
            result,
            "true",
            "{}",
            vm.eval_json("JSON.stringify(__uiEventResults.rows.filter(row => !row.passed))")
                .unwrap(),
        );

        vm.close().unwrap();
    }
}

mod browser_api_xpath_result_bindings {
    use super::*;

    #[test]
    fn xpath_result_members_validate_receivers_and_convert_indices_before_algorithms() {
        let mut vm = new_parsed_test_vm(
            "https://xpath-result-bindings.test/",
            "<!doctype html><iframe id=child></iframe>",
        );
        let result = vm
            .eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/xpath-result-native-bindings.js"
            ))
            .expect("XPathResult binding matrix should complete");
        assert_eq!(vm.eval_json("__uiEventResults.total").unwrap(), "3240");
        assert_eq!(
            result,
            "true",
            "{}",
            vm.eval_json("JSON.stringify(__uiEventResults.rows.filter(row => !row.passed))")
                .unwrap()
        );

        vm.close().unwrap();
    }
}

mod canvas_webgl {
    use super::*;

    #[test]
    fn webgl_viewport_state_matches_chromium_on_html_and_offscreen_contexts() {
        let mut vm = new_storage_test_vm("https://webgl-viewport.test/");
        let result = vm
            .eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/webgl-viewport.js"))
            .expect("WebGL viewport state matrix should pass");
        assert_eq!(
            result,
            r#"["html:webgl","offscreen:webgl","html:webgl2","offscreen:webgl2"]"#
        );

        vm.close().unwrap();
    }
}

mod device_events {
    use super::*;

    #[test]
    fn device_event_payloads_preserve_webidl_conversions_native_brands_and_realms() {
        let mut vm = new_parsed_test_vm(
            "https://device-events.test/",
            "<!doctype html><body><iframe id=child></iframe></body>",
        );
        vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/device_events.js")).unwrap();
        assert_eq!(
            vm.eval_json("JSON.stringify(__deviceEventFailures)")
                .unwrap(),
            "[]"
        );

        vm.close().unwrap();
    }

    #[test]
    fn device_event_exposure_errors_use_the_callee_realm() {
        let mut vm = new_parsed_test_vm(
            "http://device-events.test/",
            "<!doctype html><body><iframe id=child></iframe></body>",
        );
        vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/device_event_realms.js")).unwrap();
        assert_eq!(
            vm.eval_json("JSON.stringify(__nodeReplacementResults.failures)")
                .unwrap(),
            "[]"
        );

        vm.close().unwrap();
    }
}

mod document_create_event {
    use super::*;

    #[test]
    fn document_create_event_preserves_legacy_interfaces_and_native_dispatch() {
        let mut vm = new_parsed_test_vm(
            "https://document-create-event.test/",
            "<!doctype html><body><iframe></iframe></body>",
        );
        vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/document_create_event.js")).unwrap();
        assert_eq!(
            vm.eval_json("__documentCreateEventResults.complete")
                .unwrap(),
            "true"
        );
        assert_eq!(
            vm.eval_json("__documentCreateEventResults.total").unwrap(),
            "1648"
        );
        assert_eq!(
            vm.eval_json(
                "JSON.stringify(__documentCreateEventResults.checks.filter(row => !row.passed))"
            )
            .unwrap(),
            "[]"
        );

        vm.close().unwrap();
    }
}

mod dom_elements_dom_surface_extracted_element_and_document_behavior {
    use super::*;

    #[test]
    fn svg_create_rect_supports_capability_detection_and_detached_float_values() {
        let mut vm = new_storage_test_vm("https://svg-rect.test/");
        assert_eq!(
            vm.eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/svg-create-rect.js"
            ))
            .expect("SVGRect contract should pass"),
            "svg-create-rect:ok"
        );

        vm.close().unwrap();
    }
}

mod dom_elements_ping_namespaces {
    use super::*;

    #[test]
    fn hyperlink_ping_reflection_preserves_foreign_namespace_attributes() {
        let mut vm = new_parsed_test_vm(
            "https://ping-namespace.test/",
            "<!doctype html><html><body></body></html>",
        );
        let result = vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_elements/ping_namespaces.js")).unwrap();
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(result["total"], 1008);
        assert_eq!(result["failures"], serde_json::json!([]), "{result}");

        vm.close().unwrap();
    }
}

mod dom_elements_text_controls {
    use super::*;

    #[test]
    fn exec_command_insert_html_matches_chromium_text_control_matrix() {
        let mut vm = new_storage_test_vm("https://exec-command-insert-html-matrix.test/");
        let failures = vm
            .eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/exec-command-insert-html.js"
            ))
            .expect("InsertHTML text control matrix should evaluate");
        assert_eq!(
            failures, "[]",
            "InsertHTML compatibility failures: {failures}"
        );

        vm.close().unwrap();
    }
}

mod dom_xhr_computed_style_css_computed_background {
    use super::*;

    #[test]
    fn css_computed_background_preserves_coordinated_layers() {
        let mut vm =
            new_parsed_test_vm("https://computed-background.test/", "<!doctype html><body>");
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/computed_style/css_computed_background.js")).unwrap(),
            "true"
        );

        vm.close().unwrap();
    }
}

mod dom_xhr_computed_style_css_computed_font {
    use super::*;

    #[test]
    fn css_computed_font_serializes_resolved_longhands_and_retains_values() {
        let mut vm = new_parsed_test_vm("https://computed-font.test/", "<!doctype html><body>");
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/computed_style/css_computed_font.js")).unwrap(),
            "true"
        );

        vm.close().unwrap();
    }

    #[test]
    fn css_computed_font_size_adjust_uses_native_reset_and_cascade() {
        let mut vm = new_parsed_test_vm("https://font-size-adjust.test/", "<!doctype html><body>");
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/computed_style/css_computed_font_size_adjust.js"))
                .unwrap(),
            "true"
        );

        vm.close().unwrap();
    }
}

mod dom_xhr_computed_style_css_computed_map_enumeration {
    use super::*;

    #[test]
    fn css_computed_map_enumeration_uses_native_declarations_across_all_iterators() {
        let mut vm = new_parsed_test_vm(
            "https://computed-map-enumeration.test/",
            "<!doctype html><body><iframe id=child></iframe>",
        );
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/computed_style/css_computed_map_enumeration.js"))
                .unwrap(),
            "true"
        );

        vm.close().unwrap();
    }
}

mod dom_xhr_computed_style_css_variable_fonts {
    use super::*;

    #[test]
    fn css_variable_fonts_parse_native_declarations_in_live_and_windowless_documents() {
        let mut vm = new_parsed_test_vm("https://variable-fonts.test/", "<!doctype html><body>");
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/computed_style/css_variable_font_declarations.js"))
                .unwrap(),
            "true"
        );

        vm.close().unwrap();
    }

    #[test]
    fn css_variable_fonts_resolve_cascade_and_reset_with_font_shorthand() {
        let mut vm = new_parsed_test_vm("https://variable-fonts.test/", "<!doctype html><body>");
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/computed_style/css_variable_font_computation.js"))
                .unwrap(),
            "true"
        );

        vm.close().unwrap();
    }
}

mod dom_xhr_cssom_extracted_css_text_and_detached {
    use super::*;

    #[test]
    fn cssom_preparsed_write_preserves_mutations_and_custom_element_observations() {
        let mut vm = new_storage_test_vm("https://cssom-preparsed-write.test/");
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/cssom/extracted/cssom_preparsed_write.js"))
                .expect("CSSOM writes should preserve callback-visible state"),
            "ok"
        );

        vm.close().unwrap();
    }
}

mod dom_xhr_cssom_extracted_declaration_aliases {
    use super::*;

    #[test]
    fn css_property_shells_keep_supports_and_declarations_consistent() {
        let mut vm = new_parsed_test_vm(
            "https://css-property-shells.test/",
            "<!doctype html><body></body>",
        );
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/cssom/extracted/css_property_shells.js")).unwrap(),
            "true"
        );

        vm.close().unwrap();
    }
}

mod dom_xhr_cssom_extracted_declarations {
    use super::*;

    #[test]
    fn removing_all_clears_detached_and_rule_declarations() {
        let mut vm = new_parsed_test_vm(
            "https://css-all-removal.test/",
            "<!doctype html><body><iframe id=child></iframe>",
        );
        assert_eq!(vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/cssom/extracted/css_all_removal.js")).unwrap(), "true");

        vm.close().unwrap();
    }
}

mod dom_xhr_cssom_extracted_fonts {
    use super::*;

    #[test]
    fn css_font_feature_rule_receivers_use_native_brands_before_conversion() {
        let mut vm = new_parsed_test_vm(
            "https://css-font-feature-receivers.test/",
            "<!doctype html><body><iframe id=child></iframe>",
        );
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/cssom/extracted/css_font_feature_rule_receivers.js"))
                .unwrap(),
            "true"
        );

        vm.close().unwrap();
    }

    #[test]
    fn css_font_feature_map_receivers_preserve_cross_realm_native_operations() {
        let mut vm = new_parsed_test_vm(
            "https://css-font-feature-map-receivers.test/",
            "<!doctype html><body><iframe id=child></iframe>",
        );
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/cssom/extracted/css_font_feature_map_receivers.js"))
                .unwrap(),
            "true"
        );

        vm.close().unwrap();
    }
}

mod dom_xhr_cssom_extracted_grouping_rules {
    use super::*;

    #[test]
    fn css_starting_style_rules_share_native_grouping_lifecycle_and_realms() {
        let mut vm = new_parsed_test_vm(
            "https://css-starting-style.test/",
            "<!doctype html><body><iframe id=child></iframe>",
        );
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/cssom/extracted/css_starting_style.js")).unwrap(),
            "true"
        );

        vm.close().unwrap();
    }

    #[test]
    fn css_grouping_rule_native_receivers_share_child_lists() {
        let mut vm = new_parsed_test_vm(
            "https://css-grouping-receivers.test/",
            "<!doctype html><body><iframe id=child></iframe>",
        );
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/cssom/extracted/css_grouping_receivers.js")).unwrap(),
            "true"
        );

        vm.close().unwrap();
    }
}

mod dom_xhr_cssom_extracted_rule_interfaces {
    use super::*;

    #[test]
    fn css_font_palette_values_rules_preserve_native_values_and_lifecycle() {
        let mut vm = new_parsed_test_vm(
            "https://css-font-palette-values.test/",
            "<!doctype html><body><iframe id=child></iframe>",
        );
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/cssom/extracted/css_font_palette_values.js")).unwrap(),
            "true"
        );

        vm.close().unwrap();
    }

    #[test]
    fn css_font_palette_values_getters_validate_native_receivers_across_realms() {
        let mut vm = new_parsed_test_vm(
            "https://css-font-palette-receivers.test/",
            "<!doctype html><body><iframe id=child></iframe>",
        );
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/cssom/extracted/css_font_palette_receivers.js"))
                .unwrap(),
            "true"
        );

        vm.close().unwrap();
    }
}

mod dom_xhr_cssom_extracted_stylesheets_and_at_rules {
    use super::*;

    #[test]
    fn css_page_rule_selector_resets_preserve_native_rules_and_wrappers() {
        let mut vm = new_parsed_test_vm(
            "https://css-page-selector-reset.test/",
            "<!doctype html><html><head></head><body></body></html>",
        );
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/cssom/extracted/css_page_selector_resets.js"))
                .unwrap(),
            r#"{"cases":114,"failures":[]}"#
        );

        vm.close().unwrap();
    }
}

mod dom_xhr_dom_xpath_and_selectors {
    use super::*;

    #[test]
    fn xpath_compiled_expressions_preserve_namespaces_brands_and_realms() {
        let mut vm = new_parsed_test_vm(
            "https://xpath-expression.test/",
            "<html><body></body></html>",
        );
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/dom/xpath_compiled_expressions.js"))
                .expect("compiled XPath expression fixture should evaluate"),
            "true"
        );

        vm.close().unwrap();
    }

    #[test]
    fn xpath_evaluation_uses_context_document_after_resolver_callbacks() {
        let mut vm =
            new_parsed_test_vm("https://xpath-context.test/", "<html><body></body></html>");
        assert_eq!(
            vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/dom/xpath_context_documents.js"))
                .expect("XPath context document fixture should evaluate"),
            "true"
        );

        vm.close().unwrap();
    }
}

mod dom_xhr_shadow_dom {
    use super::*;

    #[test]
    fn html_fragment_replacement_distinguishes_shadow_roots_from_inert_template_contents() {
        let mut vm = new_parsed_test_vm(
            "https://fragment-custom-elements.test/",
            "<!doctype html><html><head></head><body></body></html>",
        );
        let probe = include_str!(
            "script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/dom_xhr/html_fragment_custom_elements.js"
        );
        let result = vm
            .eval_json(&format!("JSON.stringify({probe})"))
            .expect("fragment custom element probe should evaluate");
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        let rows = result["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 12);
        for row in rows {
            assert_eq!(row["upgraded"], true, "{row}");
            assert_eq!(
                row["events"],
                serde_json::json!(["constructed", "connected"]),
                "{row}"
            );
            if row["kind"] == "template" {
                assert_eq!(row["inert"], true, "{row}");
                assert_eq!(row["before"], serde_json::json!([]), "{row}");
            }
        }
        assert_eq!(
            result["realmInfo"],
            serde_json::json!({"distinctObject": true, "distinctTypeError": true})
        );

        vm.close().unwrap();
    }
}

mod event_receivers {
    use super::*;

    #[test]
    fn event_bindings_validate_native_receivers_before_conversion_in_the_callee_realm() {
        let mut vm = new_parsed_test_vm(
            "https://event-receivers.test/",
            "<!doctype html><body><iframe id=child></iframe></body>",
        );
        vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/event_receivers.js")).unwrap();
        assert_eq!(
            vm.eval_json("JSON.stringify(globalThis.__eventReceiverFailures)")
                .unwrap(),
            "[]"
        );

        vm.close().unwrap();
    }
}

mod exception_constructor_strings {
    use super::*;

    #[test]
    fn exception_constructors_preserve_utf16_and_conversion_order() {
        let mut vm = new_parsed_test_vm(
            "https://exception-constructor-strings.test/",
            "<!doctype html><body></body>",
        );
        let result = vm.eval_json(&format!(
            r#"(() => {{
                {fixture}
                const child = document.body.appendChild(document.createElement('iframe')).contentWindow;
                return JSON.stringify({{main:exceptionConstructorStringsProbe(window),child:exceptionConstructorStringsProbe(child)}});
            }})()"#,
            fixture = include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/exception-constructor-strings.js"),
        )).expect("exception constructor argument checks should complete");
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        for realm in ["main", "child"] {
            assert_eq!(result[realm]["failures"], serde_json::json!([]), "{result}");
            assert_eq!(
                result[realm]["rows"].as_array().unwrap().len(),
                188,
                "{result}"
            );
        }

        vm.close().unwrap();
    }

    #[test]
    fn websocket_stream_close_info_stops_at_conversion_failures() {
        let mut vm = new_parsed_test_vm(
            "https://websocket-close-info.test/",
            "<!doctype html><body></body>",
        );
        let result = vm.eval_json(&format!(
            r#"(() => {{
                {fixture}
                const child = document.body.appendChild(document.createElement('iframe')).contentWindow;
                return JSON.stringify({{main:websocketCloseInfoProbe(window),child:websocketCloseInfoProbe(child)}});
            }})()"#,
            fixture = include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/websocket-close-info.js"),
        )).expect("WebSocketStream close dictionary checks should complete");
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        for realm in ["main", "child"] {
            assert_eq!(result[realm]["failures"], serde_json::json!([]), "{result}");
            assert_eq!(
                result[realm]["rows"].as_array().unwrap().len(),
                22,
                "{result}"
            );
        }

        vm.close().unwrap();
    }
}

mod lazy_window_surfaces {
    use super::*;

    #[test]
    fn navigator_languages_are_frozen() {
        let mut vm = new_storage_test_vm("https://navigator-languages.test/");
        assert_eq!(
            vm.eval_json(include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/navigator-languages.js"
            ))
            .expect("Navigator.languages must satisfy the FrozenArray contract"),
            "ok"
        );

        vm.close().unwrap();
    }
}

mod native_exception_stack_capture {
    use super::*;

    #[test]
    fn native_exception_stacks_ignore_mutated_javascript_capture_helpers() {
        let mut vm = new_parsed_test_vm(
            "https://dom-exception-native-stacks.test/",
            "<!doctype html><body></body>",
        );
        let actual = vm
            .eval_json(&format!(
                r#"(() => {{
            {fixture}
            const child = document.body.appendChild(document.createElement('iframe')).contentWindow;
            return JSON.stringify({{
                main: domExceptionStackBoundariesProbe(window),
                child: domExceptionStackBoundariesProbe(child),
            }});
        }})()"#,
                fixture = include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/dom-exception-stack-boundaries.js"),
            ))
            .expect("native exception stack boundaries should evaluate");
        let actual: serde_json::Value = serde_json::from_str(&actual).unwrap();
        for realm in ["main", "child"] {
            assert_eq!(actual[realm]["failures"], serde_json::json!([]), "{actual}");
            assert_eq!(
                actual[realm]["rows"].as_array().unwrap().len(),
                29,
                "{actual}"
            );
        }

        vm.close().unwrap();
    }
}

mod observer_callbacks {
    use super::*;

    #[test]
    fn xml_serializer_ordinary_xmlns_preserves_native_attribute_namespace_identity() {
        let mut vm = new_storage_test_vm("https://ordinary-xmlns.test/");
        let result = vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/ordinary_xmlns_identity.js")).unwrap();
        assert_eq!(
            result,
            "true",
            "{}",
            vm.eval_json("JSON.stringify(__ordinaryXmlnsChecks.filter(row => !row.passed))")
                .unwrap(),
        );
        assert_eq!(vm.eval_json("__ordinaryXmlnsChecks.length").unwrap(), "324");

        vm.close().unwrap();
    }
}

mod performance_observer_contract {
    use super::*;

    #[test]
    fn performance_observer_delivery_follows_registration_order_after_reobserve() {
        let mut vm = new_storage_test_vm("https://performance-observer-registration-order.test/");
        let source = format!(
            "({}).then(result => globalThis.__registrationOrder = result, error => globalThis.__registrationOrder = {{ error: String(error) }});",
            include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/performance-observer-registration-order.js"
            ),
        );
        vm.eval_json(&source).expect("queue registered observers");
        assert_eq!(
            vm.eval_json("JSON.stringify(__registrationOrder)").unwrap(),
            r#"["second:initial","first:initial","first:reobserved","second:reobserved"]"#,
        );

        vm.close().unwrap();
    }

    #[test]
    fn performance_observer_delivery_preserves_batches_and_reentrant_registration() {
        let mut vm = new_storage_test_vm("https://performance-observer-delivery.test/");
        let source = format!(
            "({}).then(result => globalThis.__performanceDeliveryResult = result, error => globalThis.__performanceDeliveryResult = {{ error: String(error) }});",
            include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/performance-observer-delivery.js"
            ),
        );
        vm.eval_json(&source)
            .expect("queue PerformanceObserver delivery");
        assert_eq!(
            vm.eval_json("JSON.stringify(__performanceDeliveryResult)")
                .unwrap(),
            r#"{"batches":[["first","second"],["after-reobserve"]],"taken":["taken-during-callback"],"proxyCalls":2}"#,
        );

        vm.close().unwrap();
    }
}

mod queue_microtask {
    use super::*;

    #[test]
    fn webidl_callback_execution_preserves_api_exception_policies() {
        let mut vm = new_storage_test_vm("https://webidl-callback-execution.test/");
        let source = format!(
            "({}).then(result => globalThis.__callbackExecutionResult = result, error => globalThis.__callbackExecutionResult = {{ error: String(error) }});",
            include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/webidl-callback-execution.js"
            ),
        );
        vm.eval_json(&source)
            .expect("queue shared callback policy probe");
        assert_eq!(
            vm.eval_json("JSON.stringify(__callbackExecutionResult)")
                .unwrap(),
            r#"{"policyThrow":true,"policyConversionThrow":true,"streamThrow":true,"streamConversionThrow":true,"notifications":["microtask"]}"#,
        );

        vm.close().unwrap();
    }
}

mod svg_length_validation {
    use super::*;

    #[test]
    fn svg_length_absolute_unit_roundtrips_preserve_float_precision() {
        let mut vm = new_parsed_test_vm(
            "https://svg-length-absolute-roundtrip.test/",
            "<!doctype html><body><iframe></iframe>",
        );
        // The probe also runs unchanged in Chromium. String formatting and its
        // large-length clamp are recorded separately from float rounding.
        let probe = include_str!(
            "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/svg-length-absolute-roundtrip.js"
        );
        let validate = r#"(rows => {
          const check = (ok, label) => { if (!ok) throw Error(label); };
          const bits = new Int32Array(1);
          const floats = new Float32Array(bits.buffer);
          const ordered = value => {
            floats[0] = value;
            const word = bits[0];
            return word < 0 ? -2147483648 - word : word;
          };
          const near = (actual, expected, label) => {
            check(Number.isFinite(actual) && actual === Math.fround(actual), label + ' finite float');
            check(Math.abs(ordered(actual) - ordered(expected)) <= 1,
              label + ': ' + actual + ' versus ' + expected);
          };
          for (const row of rows) {
            const label = [row.realm, row.kind, row.unit, row.input, row.field].join(':');
            const factor = {cm: 96 / 2.54, in: 96, px: 1}[row.unit];
            const unit = {cm: 6, in: 8, px: 5}[row.unit];
            const input = Math.fround(row.input);
            const specified = row.field === 'value' ? Math.fround(input / factor) : input;
            const user = row.field === 'value' ? input : Math.fround(input * factor);
            check(row.first.unit === unit, label + ' preserved unit');
            check(row.first.specified === specified, label + ' float specified units');
            near(row.first.value, user, label + ' user-unit readback');
            if (row.kind !== 'standalone') {
              check(row.serialized === row.first.text, label + ' reflected text');
            }
            check(row.reparsed.unit === unit, label + ' reparsed unit');
            check(row.reparsed.specified === row.first.specified, label + ' reparsed specified units');
            near(row.reparsed.value, row.first.value, label + ' reparsed user units');
            check(row.pixels.unit === 5, label + ' converted px unit');
            check(row.pixels.value === row.first.value, label + ' converted user units');
            check(row.pixels.specified === row.pixels.value, label + ' converted specified units');
            check(row.roundtrip.unit === unit, label + ' roundtrip unit');
            near(row.roundtrip.value, row.first.value, label + ' roundtrip user units');
            near(row.roundtrip.specified, row.first.specified, label + ' roundtrip specified units');
          }
          return rows.length;
        })"#;
        assert_eq!(
            vm.eval_json(&format!("{validate}({probe})")).expect(
                "absolute-unit setters, serialization and conversions should retain float precision"
            ),
            "324"
        );

        vm.close().unwrap();
    }
}

mod touch_event_webidl {
    use super::*;

    #[test]
    fn touch_events_use_typed_dictionaries_native_sequences_and_receivers() {
        let mut vm = new_parsed_test_vm(
            "https://touch-event-webidl.test/",
            "<!doctype html><body><iframe></iframe></body>",
        );
        vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/touch_event_webidl.js")).unwrap();
        assert_eq!(
            vm.eval_json("__touchEventWebIdlResults.complete").unwrap(),
            "true"
        );
        assert_eq!(
            vm.eval_json("__touchEventWebIdlResults.total").unwrap(),
            "1046"
        );
        assert_eq!(
            vm.eval_json(
                "JSON.stringify(__touchEventWebIdlResults.checks.filter(row => !row.passed))"
            )
            .unwrap(),
            "[]"
        );

        vm.close().unwrap();
    }
}

mod webidl_fetch_webidl_and_transform_streams {
    use super::*;

    #[test]
    fn text_codec_runtime_preserves_streaming_bom_and_fatal_errors() {
        let mut vm = new_storage_test_vm("https://text-codec-runtime.test/");
        let source = format!(
            "({}).then(result => globalThis.__textCodecRuntimeResult = result, error => globalThis.__textCodecRuntimeResult = {{ error: String(error) }});",
            include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/text-codec-runtime.js"
            ),
        );
        vm.eval_json(&source)
            .expect("queue shared text codec probe");
        assert_eq!(
            vm.eval_json("JSON.stringify(__textCodecRuntimeResult)")
                .unwrap(),
            r#"{"split":"€","utf8":"hé","legacy":"太平洋","bomKept":true,"fatal":["TypeError","TypeError"]}"#,
        );

        vm.close().unwrap();
    }
}

mod webidl_receivers_dom {
    use super::*;

    #[test]
    fn legacy_node_arguments_use_native_brands_and_callee_realms() {
        let mut vm = new_parsed_test_vm(
            "https://node-arguments.test/",
            "<!doctype html><body><iframe id=child></iframe></body>",
        );
        vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/webidl_receivers/node_arguments.js")).unwrap();
        assert_eq!(
            vm.eval_json("JSON.stringify(globalThis.__nodeArgumentResults.failures)")
                .unwrap(),
            "[]"
        );

        vm.close().unwrap();
    }

    #[test]
    fn legacy_node_relations_share_native_trees_across_documents() {
        let mut vm = new_parsed_test_vm(
            "https://node-relations.test/",
            "<!doctype html><body><iframe id=child></iframe></body>",
        );
        vm.eval_json(include_str!("script_vm_fixture_surface/fixtures/moli-renderer-v8/src/script_vm/tests/webidl_receivers/node_relations.js")).unwrap();
        assert_eq!(
            vm.eval_json("JSON.stringify(globalThis.__nodeArgumentResults.failures)")
                .unwrap(),
            "[]"
        );

        vm.close().unwrap();
    }
}

mod websocket {
    use super::*;

    // Chromium/WPT target tests below are intentionally ignored. They encode the
    // WebSocket compatibility surface we still need to converge on, using local
    // snippets derived from Chromium's `external/wpt/websockets` coverage.

    #[test]
    fn websocket_error_messages_preserve_utf16_code_units() {
        let mut vm = new_parsed_test_vm(
            "https://websocket-conversion.test/",
            "<html><body></body></html>",
        );
        let probe = include_str!(
            "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/websocket-error-message-utf16.js"
        );
        assert_eq!(
            vm.eval_json(&format!(
                "{probe}\ndocument.body.innerHTML = '<iframe></iframe>';\n\
                 JSON.stringify([websocketErrorMessageUtf16Probe(window), websocketErrorMessageUtf16Probe(document.querySelector('iframe').contentWindow)])"
            )).unwrap(),
            r#"["ok","ok"]"#
        );

        vm.close().unwrap();
    }
}

mod websocket_split30_websocket_native_receivers {
    use super::*;

    #[test]
    fn websocket_receivers_match_chromium_across_realms() {
        let mut vm = new_parsed_test_vm(
            "https://websocket-receivers.test/",
            "<!doctype html><html><head></head><body></body></html>",
        );
        let expression = format!(
            "JSON.stringify(({}).failures)",
            include_str!(
                "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/websocket-receivers.js"
            )
        );
        assert_eq!(vm.eval_json(&expression).unwrap(), "[]");

        vm.close().unwrap();
    }
}

mod window_immutable_prototype_chain {
    use super::*;

    #[test]
    fn main_and_child_window_global_prototype_chains_are_immutable() {
        let mut vm = new_storage_test_vm("https://window-proxy-prototype.test/");
        let script = include_str!(
            "script_vm_fixture_surface/fixtures/moli-renderer-v8/tests/fixtures/window-global-prototypes.js"
        );
        let result = vm
            .eval_json(&format!("JSON.stringify({script})"))
            .expect("Window global prototype probe should evaluate");
        let result: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(result["checks"], 142);
        assert_eq!(result["failures"], serde_json::json!([]));

        vm.close().unwrap();
    }
}
