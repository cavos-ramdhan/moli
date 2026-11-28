use super::*;

#[test]
fn live_iframe_attribute_mutation_targets_computed_style_cache() {
    let mut vm = new_storage_test_vm("https://detached-iframe-attribute-style-cache.test/");

    let before = vm
        .eval(
            r#"
(() => {
  const frame = document.createElement('iframe');
  frame.id = 'detached-attribute-style-frame';
  const frameMarkup = `
    <style>
      #detached-attribute-outside { color: rgb(1, 2, 3); }
      #detached-attribute-target { color: rgb(7, 8, 9); }
      #detached-attribute-target[data-state="active"] { color: rgb(4, 5, 6); }
    </style>
    <body>
      <section><div id="detached-attribute-outside">outside</div></section>
      <section><div id="detached-attribute-target">target</div></section>
    </body>`;
  const frameRoot = document.documentElement || document.appendChild(document.createElement('html'));
  const frameParent = document.body || frameRoot.appendChild(document.createElement('body'));
  frameParent.appendChild(frame);
  const initialDocument = frame.contentDocument;
  initialDocument.open();
  initialDocument.write(frameMarkup);
  initialDocument.close();

  const childDocument = frame.contentDocument;
  globalThis.__detachedAttributeStyleFrame = frame;
  globalThis.__detachedAttributeStyleOutside = childDocument.getElementById('detached-attribute-outside');
  globalThis.__detachedAttributeStyleTarget = childDocument.getElementById('detached-attribute-target');

  const outside = frame.contentWindow.getComputedStyle(globalThis.__detachedAttributeStyleOutside);
  const target = frame.contentWindow.getComputedStyle(globalThis.__detachedAttributeStyleTarget);
  globalThis.__detachedAttributeStyleComputed = target;
  return `${outside.color}|${target.color}`;
})()
"#,
        )
        .expect("live iframe attribute style cache setup should evaluate");

    assert_eq!(before, "rgb(1, 2, 3)|rgb(7, 8, 9)");
    let child_document = owner_document_handle_for_element_id(&vm, "detached-attribute-target");
    assert!(computed_style_cache_entry_count_for_document(&vm, child_document) > 0);

    let mutation_result = vm.eval(
        r#"
(() => {
  globalThis.__detachedAttributeStyleTarget.setAttribute('data-state', 'active');
  return [
    globalThis.__detachedAttributeStyleTarget.getAttribute('data-state'),
    globalThis.__detachedAttributeStyleTarget.hasAttribute('data-state'),
    globalThis.__detachedAttributeStyleFrame.contentDocument.querySelector('#detached-attribute-target[data-state="active"]') ===
      globalThis.__detachedAttributeStyleTarget
  ].join('|');
})()
"#,
    )
    .expect("live iframe attribute mutation should evaluate");
    assert_eq!(mutation_result, "active|true|true");

    let after = vm
        .eval(
            r#"
(() => {
  const frame = globalThis.__detachedAttributeStyleFrame;
  const outside = frame.contentWindow.getComputedStyle(globalThis.__detachedAttributeStyleOutside);
  const target = frame.contentWindow.getComputedStyle(globalThis.__detachedAttributeStyleTarget);
  const heldTarget = globalThis.__detachedAttributeStyleComputed;
  delete globalThis.__detachedAttributeStyleFrame;
  delete globalThis.__detachedAttributeStyleOutside;
  delete globalThis.__detachedAttributeStyleTarget;
  delete globalThis.__detachedAttributeStyleComputed;
  return `${outside.color}|${target.color}|${heldTarget.color}`;
})()
"#,
        )
        .expect("live iframe attribute style cache mutation should evaluate");

    assert_eq!(after, "rgb(1, 2, 3)|rgb(4, 5, 6)|rgb(4, 5, 6)");
    assert!(computed_style_cache_entry_count_for_document(&vm, child_document) > 0);
}

#[cfg(feature = "devtools")]
#[test]
fn inspector_runtime_evaluate_uses_child_context_window_surface() {
    let mut vm = new_storage_test_vm("https://inspector-child-window-viewport.test/");
    vm.eval(
        r#"
(() => {
  const frame = document.createElement('iframe');
  frame.style.width = '300px';
  frame.style.height = '65px';
  frame.src = 'data:text/html,<!doctype html><body>cross-origin child</body>';
  (document.body || document.documentElement || document).appendChild(frame);
})()
"#,
    )
    .expect("Inspector child Window viewport setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();
    let child_context_id = vm
        .live_child_default_runtime_realm_inventory()
        .into_iter()
        .map(|realm| realm.context_id)
        .next()
        .expect("Inspector child Window viewport realm should materialize");
    let child_context_ptr = {
        let realm = vm
            .child_frame_realm_store
            .get(&child_context_id)
            .expect("Inspector child Window viewport realm record should exist");
        &realm.context as *const v8::Global<v8::Context>
    };
    vm.with_context_scope_by_ptr(child_context_ptr, |scope, _host_ptr| {
        let global = scope.get_current_context().global(scope);
        let function = v8::Function::builder(inspector_active_child_window_scope_callback)
            .build(scope)
            .ok_or_else(|| anyhow::anyhow!("failed to create Inspector owner-scope probe"))?;
        let _ = global.define_own_property(
            scope,
            crate::util::v8str(scope, "__inspectorActiveChildWindowScope").into(),
            function.into(),
            v8::PropertyAttribute::DONT_ENUM,
        );
        Ok(())
    })
    .expect("Inspector child owner-scope probe should install");

    let messages = vm
        .dispatch_inspector_protocol_message(
            &serde_json::json!({
                "id": 41,
                "method": "Runtime.evaluate",
                "params": {
                    "contextId": child_context_id,
                    "expression": r#"(async () => {
                      await Promise.resolve();
                      return [
                        __inspectorActiveChildWindowScope(),
                        innerWidth,
                        innerHeight,
                        matchMedia('(width: 300px)').matches,
                        matchMedia('(prefers-reduced-motion: no-preference)').matches
                      ].join('|');
                    })()"#,
                    "awaitPromise": true,
                    "returnByValue": true
                }
            })
            .to_string(),
        )
        .expect("Runtime.evaluate should dispatch to the child execution context");
    let response = messages
        .iter()
        .find(|message| message["id"] == serde_json::json!(41))
        .expect("Runtime.evaluate should return a response");

    assert_eq!(
        response["result"]["result"]["value"],
        serde_json::json!("true|300|65|true|true"),
        "Inspector dispatch must establish the same child browsing-context owner scope as page script execution"
    );

    let top_result = vm
        .eval("[innerWidth, innerHeight].join('|')")
        .expect("top Window viewport should remain top-level after Inspector child evaluation");
    assert_eq!(top_result, "1920|1080");
}

#[cfg(feature = "devtools")]
#[test]
fn inspector_default_runtime_evaluate_masks_ambient_child_owner_scope() {
    let mut vm = new_storage_test_vm("https://inspector-top-window-viewport.test/");
    vm.eval(
        r#"
(() => {
  const frame = document.createElement('iframe');
  frame.style.width = '300px';
  frame.style.height = '65px';
  frame.src = 'data:text/html,<!doctype html><body>child owner</body>';
  (document.body || document.documentElement || document).appendChild(frame);
})()
"#,
    )
    .expect("Inspector top Window viewport setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();
    let child_context_id = vm
        .live_child_default_runtime_realm_inventory()
        .into_iter()
        .map(|realm| realm.context_id)
        .next()
        .expect("Inspector child owner realm should materialize");
    let child_handle = vm
        .child_frame_realm_store
        .get(&child_context_id)
        .expect("Inspector child owner realm record should exist")
        .child_handle;
    let top_context_ptr =
        &vm.current_main_world().unwrap().context as *const v8::Global<v8::Context>;
    vm.with_context_scope_by_ptr(top_context_ptr, |scope, _host_ptr| {
        let _previous =
            crate::native_bridge::enter_active_child_window_scope(scope, Some(child_handle));
        Ok(())
    })
    .expect("ambient child owner scope should install");

    let messages = vm
        .dispatch_inspector_protocol_message(
            &serde_json::json!({
                "id": 42,
                "method": "Runtime.evaluate",
                "params": {
                    "expression": "[innerWidth, innerHeight].join('|')",
                    "returnByValue": true
                }
            })
            .to_string(),
        )
        .expect("default Runtime.evaluate should dispatch");
    let response = messages
        .iter()
        .find(|message| message["id"] == serde_json::json!(42))
        .expect("default Runtime.evaluate should return a response");
    assert_eq!(
        response["result"]["result"]["value"],
        serde_json::json!("1920|1080"),
        "the default Inspector realm must mask an unrelated ambient child owner"
    );

    let restored = vm
        .with_context_scope_by_ptr(top_context_ptr, |scope, _host_ptr| {
            let restored = crate::native_bridge::active_child_window_handle(scope);
            let _previous = crate::native_bridge::enter_active_child_window_scope(scope, None);
            Ok(restored)
        })
        .expect("ambient child owner scope should be inspectable");
    assert_eq!(restored, Some(child_handle));
}

#[test]
fn child_frame_computed_style_wrapper_reuses_target_context_between_property_reads() {
    let mut vm = new_storage_test_vm("https://child-computed-style-retention.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const frame = document.createElement('iframe');
  (document.body || document.documentElement || document).appendChild(frame);
  const childDocument = frame.contentWindow.document;
  childDocument.open();
  childDocument.write('<style>body { color: rgb(0, 128, 0); background-color: rgb(1, 2, 3); }</style><body>text</body>');
  childDocument.close();
  globalThis.__childFrameComputedStyle = frame.contentWindow.getComputedStyle(childDocument.body);
  return globalThis.__childFrameComputedStyle.color;
})()
"#,
        )
        .expect("child frame computed style setup should evaluate");

    assert_eq!(setup, "rgb(0, 128, 0)");
    let generation_after_setup = vm.computed_style_cache_generation_for_document_for_test(document);

    let result = vm
        .eval(
            r#"
(() => {
  const style = globalThis.__childFrameComputedStyle;
  return [
    style.getPropertyValue('color'),
    style.getPropertyValue('background-color'),
    style.getPropertyValue('display')
  ].join('|');
})()
"#,
        )
        .expect("child frame computed style property reads should evaluate");
    let generation_after_reads = vm.computed_style_cache_generation_for_document_for_test(document);

    assert_eq!(result, "rgb(0, 128, 0)|rgb(1, 2, 3)|block");
    assert_eq!(generation_after_reads, generation_after_setup);
}

#[test]
fn removed_iframe_clears_child_document_computed_style_cache() {
    let mut vm = new_storage_test_vm("https://child-computed-style-removal.test/");
    let document = vm.document_handle_for_test();

    let initial = vm
        .eval(
            r#"
(() => {
  const body = document.body || document.documentElement || document;
  globalThis.__styleCacheFrame = document.createElement('iframe');
  globalThis.__styleCacheFrame.id = 'style-cache-reattach-frame';
  body.appendChild(globalThis.__styleCacheFrame);
  const childDocument = globalThis.__styleCacheFrame.contentWindow.document;
  childDocument.open();
  childDocument.write('<style>body { color: rgb(0, 128, 0); }</style><body>text</body>');
  childDocument.close();
  return globalThis.__styleCacheFrame.contentWindow.getComputedStyle(childDocument.body).color;
})()
"#,
        )
        .expect("child frame computed style setup should evaluate");

    assert_eq!(initial, "rgb(0, 128, 0)");
    let retired_child_document =
        child_document_handle_for_frame_id(&vm, "style-cache-reattach-frame");
    assert!(vm.document_style_world_is_active_for_test(retired_child_document));
    assert!(vm.computed_style_cache_entry_count_for_document_for_test(document) > 0);

    let removed = vm
        .eval(
            r#"
(() => {
  globalThis.__styleCacheFrame.remove();
  return String(globalThis.__styleCacheFrame.contentWindow === null);
})()
"#,
        )
        .expect("child frame removal should evaluate");

    assert_eq!(removed, "true");
    assert!(!vm.document_style_world_is_active_for_test(retired_child_document));
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        0
    );

    let reattached = vm
        .eval(
            r#"
(() => {
  (document.body || document.documentElement || document).appendChild(globalThis.__styleCacheFrame);
  const childDocument = globalThis.__styleCacheFrame.contentWindow.document;
  childDocument.open();
  childDocument.write('<style>body { color: rgb(1, 2, 3); }</style><body>text</body>');
  childDocument.close();
  const color = globalThis.__styleCacheFrame.contentWindow.getComputedStyle(childDocument.body).color;
  delete globalThis.__styleCacheFrame;
  return color;
})()
"#,
        )
        .expect("reattached child frame computed style should evaluate");

    assert_eq!(reattached, "rgb(1, 2, 3)");
    let child_document = child_document_handle_for_frame_id(&vm, "style-cache-reattach-frame");
    assert!(computed_style_cache_entry_count_for_document(&vm, child_document) > 0);
}

#[test]
fn held_child_frame_computed_style_is_empty_after_srcdoc_navigation() {
    let mut vm = new_storage_test_vm("https://held-child-computed-style-srcdoc.test/");
    let document = vm.document_handle_for_test();

    vm.eval(
        r#"
(() => {
  const body = document.body || document.documentElement || document;
  const frame = document.createElement('iframe');
  frame.id = 'held-srcdoc-frame';
  frame.srcdoc = '<style>body { color: rgb(0, 128, 0); }</style><body>first</body>';
  body.appendChild(frame);
})()
"#,
    )
    .expect("first child srcdoc navigation should queue");
    assert!(
        vm.run_next_child_navigation_commit_body_for_test()
            .expect("typed child navigation-commit body should succeed")
            .is_some(),
        "the first srcdoc Document must commit on its own owner turn"
    );

    let before_replacement = vm
        .eval(
            r#"
(() => {
  const frame = document.getElementById('held-srcdoc-frame');
  const firstDocument = frame.contentDocument;
  const held = frame.contentWindow.getComputedStyle(firstDocument.body);
  globalThis.__heldSrcdocFirstDocument = firstDocument;
  globalThis.__heldSrcdocComputedStyle = held;
  const before = `${held.length > 0}:${held.color}`;

  let symbolError = 'none';
  try {
    frame.srcdoc = Symbol('srcdoc');
  } catch (error) {
    symbolError = error.name;
  }
  const afterFailedSrcdoc =
    `${symbolError}:${held.length > 0}:${held.color}:${frame.contentDocument === firstDocument}`;

  let srcSymbolError = 'none';
  try {
    frame.src = Symbol('src');
  } catch (error) {
    srcSymbolError = error.name;
  }
  const afterFailedSrc =
    `${srcSymbolError}:${held.length > 0}:${held.color}:${frame.contentDocument === firstDocument}`;

  frame.srcdoc = '<style>body { color: rgb(1, 2, 3); }</style><body>second</body>';
  return `${before}|${afterFailedSrcdoc}|${afterFailedSrc}`;
})()
"#,
        )
        .expect("held child frame pre-replacement state should evaluate");
    assert!(
        vm.run_next_child_navigation_commit_body_for_test()
            .expect("typed child navigation-commit body should succeed")
            .is_some(),
        "the replacement srcdoc Document must commit on a later owner turn"
    );
    let after_replacement = vm
        .eval(
            r#"
(() => {
  const frame = document.getElementById('held-srcdoc-frame');
  const held = globalThis.__heldSrcdocComputedStyle;
  const firstDocument = globalThis.__heldSrcdocFirstDocument;
  const oldHeld = `${held.length}:${held.color}`;
  const secondDocument = frame.contentDocument;
  const fresh = frame.contentWindow.getComputedStyle(secondDocument.body).color;
  return `${oldHeld}|${fresh}|${firstDocument === secondDocument}`;
})()
"#,
        )
        .expect("held child frame post-replacement state should evaluate");

    assert_eq!(
        format!("{before_replacement}|{after_replacement}"),
        "true:rgb(0, 128, 0)|TypeError:true:rgb(0, 128, 0):true|TypeError:true:rgb(0, 128, 0):true|0:|rgb(1, 2, 3)|false"
    );
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );
}

#[test]
fn repeated_iframe_navigation_retires_each_previous_document_style_world() {
    let mut vm = new_storage_test_vm("https://child-style-world-retirement.test/");
    let main_document = vm.document_handle_for_test();

    vm.eval(
        r#"
(() => {
  const frame = document.createElement('iframe');
  frame.id = 'style-world-churn-frame';
  frame.srcdoc = '<style>body { color: rgb(0, 128, 0); }</style><body data-generation="0">first</body>';
  (document.body || document.documentElement || document).appendChild(frame);
  getComputedStyle(document.documentElement).display;
})()
"#,
    )
    .expect("initial child style-world navigation should queue");
    assert!(
        vm.run_next_child_navigation_commit_body_for_test()
            .expect("initial child navigation-commit body should succeed")
            .is_some()
    );
    assert_eq!(
        vm.eval(
            r#"
(() => {
  const frame = document.getElementById('style-world-churn-frame');
  globalThis.__heldChurnStyle = frame.contentWindow.getComputedStyle(frame.contentDocument.body);
  return globalThis.__heldChurnStyle.color;
})()
"#,
        )
        .expect("initial child style should compute"),
        "rgb(0, 128, 0)"
    );

    let mut previous_document = child_document_handle_for_frame_id(&vm, "style-world-churn-frame");
    assert!(vm.document_style_world_is_active_for_test(main_document));
    assert!(vm.document_style_world_is_active_for_test(previous_document));
    let steady_active_worlds = vm.active_document_style_world_count_for_test();
    assert_eq!(steady_active_worlds, 2);

    for generation in 1..=8 {
        let navigation = format!(
            r#"
(() => {{
  const frame = document.getElementById('style-world-churn-frame');
  globalThis.__heldChurnStyle = frame.contentWindow.getComputedStyle(frame.contentDocument.body);
  globalThis.__heldChurnInlineStyle = frame.contentDocument.createElement('div').style;
  globalThis.__heldChurnInlineStyle.width = '17px';
  frame.srcdoc = '<body data-generation="{generation}">next</body>';
}})()
"#
        );
        vm.eval(&navigation)
            .expect("replacement child style-world navigation should queue");
        assert!(
            vm.run_next_child_navigation_commit_body_for_test()
                .expect("replacement child navigation-commit body should succeed")
                .is_some()
        );

        let current_document = child_document_handle_for_frame_id(&vm, "style-world-churn-frame");
        assert_ne!(current_document, previous_document);
        assert!(
            !vm.document_style_world_is_active_for_test(previous_document),
            "the previous child Document must leave the active style-world map at commit"
        );
        assert_eq!(
            vm.eval(
                r#"
(() => {
  const frame = document.getElementById('style-world-churn-frame');
  const held = globalThis.__heldChurnStyle;
  const stale = `${held.length}:${held.color}`;
  const inline = globalThis.__heldChurnInlineStyle;
  const fresh = frame.contentWindow.getComputedStyle(frame.contentDocument.body).display;
  return `${stale}|${inline.cssText}|${fresh}|${frame.contentDocument.body.dataset.generation}`;
})()
"#,
            )
            .expect("stale and current child styles should remain distinguishable"),
            format!("0:|width: 17px;|block|{generation}")
        );
        assert!(
            !vm.document_style_world_is_active_for_test(previous_document),
            "reading a held stale declaration must not recreate its retired style world"
        );
        assert!(vm.document_style_world_is_active_for_test(current_document));
        assert_eq!(
            vm.active_document_style_world_count_for_test(),
            steady_active_worlds,
            "iframe navigation churn must keep heavyweight style worlds bounded"
        );
        previous_document = current_document;
    }
}

#[test]
fn box_metrics_use_computed_display_and_real_used_sizes() {
    let mut vm = new_storage_test_vm("https://box-metrics-computed-style.test/");

    vm.eval(
        r#"
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || html.appendChild(document.createElement('head'));
  const body = document.body || html.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = `
    .test div { width: 50px; height: 30px; }
    #hidden:lang(xx) { display: none; }
    #matched[lang|='es'] { width: 80px; height: 40px; }
  `;
  head.appendChild(style);
  body.innerHTML = `
    <p id="hidden" lang="xx">hidden</p>
    <div class="test">
      <div id="matched" lang="es-MX"></div>
      <div id="unmatched" lang="mx-es"></div>
    </div>
  `;
  const hidden = document.getElementById('hidden');
  const matched = document.getElementById('matched');
  const unmatched = document.getElementById('unmatched');
"#,
    )
    .expect("prepare geometry fixture");
    publish_layout_for_test(&mut vm);
    let result = vm
        .eval(
            r#"[
    getComputedStyle(hidden).display,
    hidden.offsetWidth,
    hidden.offsetHeight,
    hidden.getClientRects().length,
    getComputedStyle(matched).width,
    matched.offsetWidth,
    getComputedStyle(matched).height,
    matched.offsetHeight,
    matched.getBoundingClientRect().width,
    matched.getBoundingClientRect().height,
    matched.getClientRects().length,
    getComputedStyle(unmatched).width,
    unmatched.offsetWidth,
    getComputedStyle(unmatched).height,
    unmatched.offsetHeight,
    unmatched.getBoundingClientRect().width
  ].join('|')"#,
        )
        .expect("box metrics should consume simple computed style facts");

    assert_eq!(
        result,
        "none|0|0|0|80px|80|40px|40|80|40|1|50px|50|30px|30|50"
    );
}

#[test]
fn box_metric_reads_published_nested_geometry_without_updating_styles() {
    let mut vm = new_storage_test_vm("https://box-metric-style-snapshot.test/");

    vm.eval(
        r#"
(() => {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || html.appendChild(document.createElement('head'));
  const body = document.body || html.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '#outer { width: 200px; } #target { width: 50%; }';
  head.appendChild(style);
  const outer = document.createElement('div');
  outer.id = 'outer';
  let parent = outer;
  for (let index = 0; index < 64; index++) {
    const layer = document.createElement('div');
    parent.appendChild(layer);
    parent = layer;
  }
  const target = document.createElement('div');
  target.id = 'target';
  parent.appendChild(target);
  body.appendChild(outer);
  return 'ready';
})()
"#,
    )
    .expect("nested box-metric fixture should initialize");
    publish_layout_for_test(&mut vm);
    let update_materializations_before = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test();

    let result = vm
        .eval("String(document.getElementById('target').offsetWidth)")
        .expect("box metric should resolve a nested percentage width");

    assert_eq!(result, "100");
    let update_materializations = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test()
        .saturating_sub(update_materializations_before);
    assert_eq!(
        update_materializations, 0,
        "a geometry read must not materialize a style-world update"
    );
}

#[test]
fn unrelated_inline_property_read_skips_logical_inset_direction_resolution() {
    let mut vm = new_storage_test_vm("https://inline-logical-inset-gate.test/");

    vm.eval(
        r#"
const html = document.documentElement || document.appendChild(document.createElement('html'));
const body = document.body || html.appendChild(document.createElement('body'));
const target = document.createElement('div');
target.id = 'target';
target.style.color = 'red';
body.appendChild(target);
"#,
    )
    .expect("inline-style fixture should initialize");
    let update_materializations_before = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test();

    let result = vm
        .eval("document.getElementById('target').style.fontSize")
        .expect("missing inline font-size should remain readable");

    assert_eq!(result, "");
    let update_materializations = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test()
        .saturating_sub(update_materializations_before);
    assert_eq!(
        update_materializations, 0,
        "a non-logical inline property must not resolve writing mode or direction"
    );
}

#[test]
fn box_metrics_round_fractional_computed_px_values() {
    let mut vm = new_storage_test_vm("https://box-metrics-fractional-style.test/");

    vm.eval(
        r#"
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || html.appendChild(document.createElement('head'));
  const body = document.body || html.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = `
    #fractional { width: 79.6px; height: 30.6px; }
  `;
  head.appendChild(style);
  body.innerHTML = `<div id="fractional"></div>`;
  const fractional = document.getElementById('fractional');
"#,
    )
    .expect("prepare geometry fixture");
    publish_layout_for_test(&mut vm);
    let result = vm
        .eval(
            r#"[
    fractional.offsetWidth,
    fractional.clientWidth,
    fractional.scrollWidth,
    fractional.offsetHeight,
    fractional.clientHeight,
    fractional.scrollHeight,
    fractional.getBoundingClientRect().width,
    fractional.getBoundingClientRect().height
  ].join('|')"#,
        )
        .expect("box metrics should round fractional computed px values");

    assert_eq!(result, "80|80|80|31|31|31|79.59375|30.59375");
}

#[test]
fn document_open_replacement_clears_inline_style_state() {
    let mut vm = new_storage_test_vm("https://document-open-style-state.test/");

    vm.eval("const fixtureRoot = document.documentElement || document.appendChild(document.createElement('html')); const fixtureBody = document.body || fixtureRoot.appendChild(document.createElement('body')); fixtureBody.innerHTML = '<div id=before style=display:block>before</div>'").expect("prepare replacement fixture");
    publish_layout_for_test(&mut vm);
    let result = vm
        .eval(
            r#"
(() => {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || html.appendChild(document.createElement('body'));

  const before = document.getElementById('before');
  before.style.display = 'block';
  const beforeStyle = before.style;
  const beforeComputed = getComputedStyle(before);
  const warmed = `${getComputedStyle(before).display}:${before.getClientRects().length}`;
  document.open();
  document.write("<!doctype html><html><body><div id='after' style='display:none'>after</div></body></html>");
  document.close();
  const after = document.getElementById('after');
  const afterStyle = after.style;
  const afterComputed = getComputedStyle(after);
  return `${warmed}|${before === after}:${beforeStyle === afterStyle}:${beforeComputed === afterComputed}|${afterStyle.display}:${afterComputed.display}:${after.getClientRects().length}:${after.offsetWidth}`;
})()
"#,
        )
        .expect("document replacement inline style state should evaluate");

    assert_eq!(result, "block:1|false:false:false|none:none:0:0");
}

#[test]
fn isolated_document_open_replacement_clears_inline_style_state() {
    let mut vm = new_storage_test_vm("https://isolated-document-open-style-state.test/");
    let context_id = vm
        .create_isolated_world("playwright-utility-replacement", false)
        .expect("isolated world should be created");

    vm.eval("const fixtureRoot = document.documentElement || document.appendChild(document.createElement('html')); const fixtureBody = document.body || fixtureRoot.appendChild(document.createElement('body')); fixtureBody.innerHTML = '<div id=before style=display:block>before</div>'").expect("prepare replacement fixture");
    publish_layout_for_test(&mut vm);
    let result = vm
        .eval_in_isolated_context(
            context_id,
            r#"
(() => {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || html.appendChild(document.createElement('body'));

  const before = document.getElementById('before');
  before.style.display = 'block';
  const beforeStyle = before.style;
  const beforeComputed = getComputedStyle(before);
  const warmed = `${beforeComputed.display}:${before.getClientRects().length}`;
  document.open();
  console.debug('--moli-set-content--');
  document.write("<!doctype html><html><body><div id='after' style='display:none'>after</div></body></html>");
  document.close();
  const after = document.getElementById('after');
  const afterStyle = after.style;
  const afterComputed = getComputedStyle(after);
  return `${warmed}|${before === after}:${beforeStyle === afterStyle}:${beforeComputed === afterComputed}|${afterStyle.display}:${afterComputed.display}:${after.getClientRects().length}:${after.offsetWidth}`;
})()
"#,
        )
        .expect("isolated document replacement inline style state should evaluate");

    assert_eq!(result, "block:1|false:false:false|none:none:0:0");
}

#[tokio::test]
async fn document_open_replacement_clears_timer_mutated_inline_style_state() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_test_vm("https://document-open-timer-style-state.test/");

    vm.exec(
        r#"
const html = document.documentElement || document.appendChild(document.createElement('html'));
const body = document.body || html.appendChild(document.createElement('body'));
body.innerHTML = "<div id='before' style='display:none'>before</div>";
setTimeout(() => { document.getElementById('before').style.display = 'block'; }, 0);
"#,
        None,
    )
    .expect("initial document replacement should run");

    vm.advance_timers_until_deadline_for_test(&loader)
        .await
        .expect("timer style mutation should drain");

    publish_layout_for_test(&mut vm);
    let warmed = vm
        .eval(
            r#"
(() => {
  const before = document.getElementById('before');
  return `${before.style.display}:${getComputedStyle(before).display}:${before.getClientRects().length}`;
})()
"#,
        )
        .expect("timer-mutated style should be observable");
    assert_eq!(warmed, "block:block:1");

    let result = vm
        .eval(
            r#"
(() => {
  document.open();
  document.write("<!doctype html><html><body><div id='after' style='display:none'>after</div></body></html>");
  document.close();
  const after = document.getElementById('after');
  return `${after.getAttribute('style')}:${after.style.display}:${getComputedStyle(after).display}:${after.getClientRects().length}:${after.offsetWidth}`;
})()
"#,
        )
        .expect("replacement after timer style mutation should evaluate");

    assert_eq!(result, "display:none:none:none:0:0");
}

#[test]
fn computed_positioned_insets_resolve_percentages_against_containing_block() {
    let mut vm = new_storage_test_vm("https://computed-inset-percent.test/");

    vm.eval(
        r#"
  const wrapper = document.createElement('div');
  wrapper.style.cssText = 'height: 20px; width: 40px; padding: 1px 2px';
  const target = document.createElement('div');
  target.style.cssText = 'position: relative; top: 10%; left: calc(25% - 2px)';
  wrapper.appendChild(target);
  (document.body || document.documentElement || document).appendChild(wrapper);
  const computed = getComputedStyle(target);
"#,
    )
    .expect("prepare geometry fixture");
    publish_layout_for_test(&mut vm);
    let result = vm
        .eval(r#"`${computed.top}|${computed.left}`"#)
        .expect("computed positioned insets should resolve percentages");

    assert_eq!(result, "2px|8px");
}

#[test]
fn computed_absolute_auto_insets_resolve_against_containing_block() {
    let mut vm = new_storage_test_vm("https://computed-absolute-auto-inset.test/");

    vm.eval(
        r#"
  const wrapper = document.createElement('div');
  wrapper.style.cssText = 'position: relative; height: 20px; width: 40px';
  const target = document.createElement('div');
  target.style.cssText = 'position: absolute; top: auto; right: 4px; bottom: 3px; left: auto';
  wrapper.appendChild(target);
  (document.body || document.documentElement || document).appendChild(wrapper);
  const computed = getComputedStyle(target);
"#,
    )
    .expect("prepare geometry fixture");
    publish_layout_for_test(&mut vm);
    let result = vm
        .eval(r#"`${computed.top}|${computed.right}|${computed.bottom}|${computed.left}`"#)
        .expect("computed absolute auto insets should resolve against the containing block");

    assert_eq!(result, "17px|4px|3px|36px");
}
