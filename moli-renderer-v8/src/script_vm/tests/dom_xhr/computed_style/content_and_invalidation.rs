use super::*;

#[test]
fn style_observation_reuses_current_world_without_materializing_an_update() {
    let mut vm = new_parsed_test_vm(
        "https://style-observation-current-world.test/",
        "<!doctype html><style>.target { color: rgb(1, 2, 3); }</style><div id=target class=target></div>",
    );
    assert_eq!(
        vm.eval("getComputedStyle(document.getElementById('target')).color")
            .expect("initial style should establish the retained world"),
        "rgb(1, 2, 3)"
    );
    let target = element_handle_by_id(&vm, "target");
    let host = vm._context_host.borrow();
    let update_materializations = host.style_world_update_materializations_for_test();
    let full_snapshots = host.style_world_full_snapshots_for_test();

    let mut observation = crate::native_bridge::element::StyleObservation::new(&host);
    let first = observation
        .read(target)
        .computed_values()
        .expect("connected target should have computed values");
    let second = observation
        .read(target)
        .computed_values()
        .expect("a repeated read should retain computed values");

    assert!(style::servo_arc::Arc::ptr_eq(&first, &second));
    assert_eq!(
        host.style_world_update_materializations_for_test(),
        update_materializations
    );
    assert_eq!(host.style_world_full_snapshots_for_test(), full_snapshots);
}

#[cfg(feature = "devtools")]
#[test]
fn accessibility_requests_reuse_the_retained_style_world() {
    let mut vm = new_parsed_test_vm(
        "https://ax-style-request.test/",
        "<!doctype html><div id=host><button>Action</button></div>",
    );
    vm.eval("host.attachShadow({mode:'closed'}).innerHTML='<button>Shadow action</button>'")
        .expect("closed shadow fixture");
    let root = vm.document_runtime.dom_host().document_node_id();
    let ax = || {
        vm.accessibility_payloads(
            root,
            moli_dom::accessibility::AccessibilityRequest::Tree { max_depth: None },
            &mut |node| u32::try_from(node.index() + 1).ok(),
        )
        .expect("AX request")
    };
    ax();
    let host = vm._context_host.borrow();
    let updates = host.style_world_update_materializations_for_test();
    let full = host.style_world_full_snapshots_for_test();
    let environments = host.style_observation_environment_resolutions_for_test();
    drop(host);
    for _ in 0..2 {
        ax();
    }
    let host = vm._context_host.borrow();
    assert_eq!(host.style_world_update_materializations_for_test(), updates);
    assert_eq!(host.style_world_full_snapshots_for_test(), full);
    assert_eq!(
        host.style_observation_environment_resolutions_for_test(),
        environments + 2,
        "each synchronous AX request resolves its document environment once"
    );
}

#[test]
fn style_observation_resolves_page_environment_once_for_all_element_reads() {
    let mut vm = new_parsed_test_vm(
        "https://style-observation-page-environment.test/",
        "<!doctype html><meta name=color-scheme content='dark light'><div id=first></div><div id=second></div>",
    );
    vm.eval("getComputedStyle(document.getElementById('first')).color")
        .expect("initial style should establish the retained world");
    let first = element_handle_by_id(&vm, "first");
    let second = element_handle_by_id(&vm, "second");
    let host = vm._context_host.borrow();
    let before = host.style_observation_environment_resolutions_for_test();

    {
        let mut observation = crate::native_bridge::element::StyleObservation::new(&host);
        assert!(observation.read(first).computed_values().is_some());
        assert!(observation.read(second).computed_values().is_some());
        assert!(observation.read(first).computed_values().is_some());
    }
    assert_eq!(
        host.style_observation_environment_resolutions_for_test() - before,
        1,
        "one synchronous observation must snapshot page-level media inputs once"
    );

    let mut next_observation = crate::native_bridge::element::StyleObservation::new(&host);
    assert!(next_observation.read(first).computed_values().is_some());
    assert_eq!(
        host.style_observation_environment_resolutions_for_test() - before,
        2,
        "a later observation must take a fresh page-level environment snapshot"
    );
}

#[test]
fn style_observation_refreshes_dirty_element_without_materializing_a_world_update() {
    let mut vm = new_parsed_test_vm(
        "https://style-observation-dirty-element.test/",
        "<!doctype html><div id=target style='color: rgb(1, 2, 3)'></div>",
    );
    assert_eq!(
        vm.eval("getComputedStyle(document.getElementById('target')).color")
            .expect("initial style should establish the retained world"),
        "rgb(1, 2, 3)"
    );
    let target = element_handle_by_id(&vm, "target");
    let before = {
        let host = vm._context_host.borrow();
        let mut observation = crate::native_bridge::element::StyleObservation::new(&host);
        observation
            .read(target)
            .computed_values()
            .expect("initial computed values")
    };
    vm.eval("document.getElementById('target').style.color = 'rgb(4, 5, 6)' ")
        .expect("inline mutation should complete");

    let host = vm._context_host.borrow();
    let update_materializations = host.style_world_update_materializations_for_test();
    let full_snapshots = host.style_world_full_snapshots_for_test();
    let mut observation = crate::native_bridge::element::StyleObservation::new(&host);
    let after = observation
        .read(target)
        .computed_values()
        .expect("dirty target should be recomputed");

    assert!(!style::servo_arc::Arc::ptr_eq(&before, &after));
    assert_eq!(
        host.style_world_update_materializations_for_test(),
        update_materializations
    );
    assert_eq!(host.style_world_full_snapshots_for_test(), full_snapshots);
}

#[test]
fn style_observation_materializes_dirty_scope_once_without_a_full_snapshot() {
    let mut vm = new_parsed_test_vm(
        "https://style-observation-dirty-source.test/",
        "<!doctype html><style id=sheet>.target { color: rgb(1, 2, 3); }</style><div id=target class=target></div>",
    );
    assert_eq!(
        vm.eval("getComputedStyle(document.getElementById('target')).color")
            .expect("initial style should establish the retained world"),
        "rgb(1, 2, 3)"
    );
    vm.eval("document.getElementById('sheet').textContent = '.target { color: rgb(4, 5, 6); }'")
        .expect("stylesheet mutation should complete");
    let target = element_handle_by_id(&vm, "target");
    let host = vm._context_host.borrow();
    let update_materializations = host.style_world_update_materializations_for_test();
    let full_snapshots = host.style_world_full_snapshots_for_test();
    let document_scopes = host.style_world_document_scope_materializations_for_test();
    let shadow_scopes = host.style_world_shadow_scope_materializations_for_test();
    let environment_resolutions = host.style_observation_environment_resolutions_for_test();

    let mut observation = crate::native_bridge::element::StyleObservation::new(&host);
    let first = observation
        .read(target)
        .computed_values()
        .expect("dirty stylesheet world should be refreshed");
    let second = observation
        .read(target)
        .computed_values()
        .expect("the refreshed world should be reused");

    assert!(style::servo_arc::Arc::ptr_eq(&first, &second));
    assert_eq!(
        host.style_world_update_materializations_for_test()
            .saturating_sub(update_materializations),
        1
    );
    assert_eq!(
        host.style_world_full_snapshots_for_test()
            .saturating_sub(full_snapshots),
        0,
        "an incremental scope update must not materialize a full style-world snapshot"
    );
    assert_eq!(
        host.style_world_document_scope_materializations_for_test(),
        document_scopes + 1
    );
    assert_eq!(
        host.style_world_shadow_scope_materializations_for_test(),
        shadow_scopes
    );
    assert_eq!(
        host.style_observation_environment_resolutions_for_test() - environment_resolutions,
        1,
        "a dirty world update must reuse its observation's page-level environment"
    );
}

#[test]
fn style_observation_reconciles_an_empty_shadow_scope_once_per_version_change() {
    let mut vm = new_parsed_test_vm(
        "https://style-observation-shadow-version.test/",
        "<!doctype html><style>#target { color: rgb(1, 2, 3); }</style><div id=shadow-host></div><div id=target></div>",
    );
    assert_eq!(
        vm.eval("getComputedStyle(document.getElementById('target')).color")
            .expect("initial style should establish the retained world"),
        "rgb(1, 2, 3)"
    );
    let update_materializations_before_shadow = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test();
    let document_scopes_before_shadow = vm
        ._context_host
        .borrow()
        .style_world_document_scope_materializations_for_test();
    let shadow_scopes_before_shadow = vm
        ._context_host
        .borrow()
        .style_world_shadow_scope_materializations_for_test();
    vm.eval("document.getElementById('shadow-host').attachShadow({ mode: 'open' })")
        .expect("an empty connected ShadowRoot should attach");
    assert_eq!(
        vm.eval("getComputedStyle(document.getElementById('target')).color")
            .expect("the first read after attachment should reconcile TreeScopes"),
        "rgb(1, 2, 3)"
    );
    assert_eq!(
        vm._context_host
            .borrow()
            .style_world_update_materializations_for_test(),
        update_materializations_before_shadow + 1,
        "one TreeScope version change must materialize one incremental update batch"
    );
    assert_eq!(
        vm._context_host
            .borrow()
            .style_world_document_scope_materializations_for_test(),
        document_scopes_before_shadow,
        "adding an empty ShadowRoot must not recollect document stylesheets"
    );
    assert_eq!(
        vm._context_host
            .borrow()
            .style_world_shadow_scope_materializations_for_test(),
        shadow_scopes_before_shadow + 1,
        "only the newly connected ShadowRoot should be materialized"
    );
    let update_materializations_after_reconciliation = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test();
    assert_eq!(
        vm.eval("getComputedStyle(document.getElementById('target')).color")
            .expect("a clean read should reuse the reconciled TreeScope universe"),
        "rgb(1, 2, 3)"
    );
    assert_eq!(
        vm._context_host
            .borrow()
            .style_world_update_materializations_for_test(),
        update_materializations_after_reconciliation,
        "a clean observation must compare versions without recollecting TreeScope sources"
    );

    vm.eval("document.getElementById('shadow-host').remove()")
        .expect("the ShadowRoot host should disconnect");
    assert_eq!(
        vm.eval("getComputedStyle(document.getElementById('target')).color")
            .expect("the first read after disconnection should remove the stale TreeScope"),
        "rgb(1, 2, 3)"
    );
    assert_eq!(
        vm._context_host
            .borrow()
            .style_world_update_materializations_for_test(),
        update_materializations_after_reconciliation + 1,
        "disconnecting a ShadowRoot host must reconcile the TreeScope universe once"
    );
    assert_eq!(
        vm._context_host
            .borrow()
            .style_world_shadow_scope_materializations_for_test(),
        shadow_scopes_before_shadow + 1,
        "removing a scope needs only its retained identity, not a source snapshot"
    );
}

#[test]
fn shadow_stylesheet_mutation_materializes_only_the_dirty_scope() {
    let mut vm = new_parsed_test_vm(
        "https://style-observation-dirty-shadow.test/",
        "<!doctype html><div id=host-a></div><div id=host-b></div>",
    );
    assert_eq!(
        vm.eval(
            r#"
const rootA = document.getElementById('host-a').attachShadow({ mode: 'open' });
rootA.innerHTML = '<style id=sheet>.target { color: rgb(1, 2, 3); }</style><span class=target></span>';
const rootB = document.getElementById('host-b').attachShadow({ mode: 'open' });
rootB.innerHTML = '<style>.target { color: rgb(4, 5, 6); }</style><span class=target></span>';
globalThis.__dirtyScopeRootA = rootA;
globalThis.__dirtyScopeRootB = rootB;
JSON.stringify([
  getComputedStyle(rootA.querySelector('.target')).color,
  getComputedStyle(rootB.querySelector('.target')).color,
]);
"#,
        )
        .expect("two ShadowRoot style worlds should initialize"),
        r#"["rgb(1, 2, 3)","rgb(4, 5, 6)"]"#
    );
    let host = vm._context_host.borrow();
    let document_scopes = host.style_world_document_scope_materializations_for_test();
    let shadow_scopes = host.style_world_shadow_scope_materializations_for_test();
    drop(host);

    assert_eq!(
        vm.eval(
            r#"
__dirtyScopeRootA.getElementById('sheet').textContent =
  '.target { color: rgb(7, 8, 9); }';
JSON.stringify([
  getComputedStyle(__dirtyScopeRootA.querySelector('.target')).color,
  getComputedStyle(__dirtyScopeRootB.querySelector('.target')).color,
]);
"#,
        )
        .expect("the dirty ShadowRoot should update"),
        r#"["rgb(7, 8, 9)","rgb(4, 5, 6)"]"#
    );
    let host = vm._context_host.borrow();
    assert_eq!(
        host.style_world_document_scope_materializations_for_test(),
        document_scopes,
        "a ShadowRoot mutation must not recollect document stylesheets"
    );
    assert_eq!(
        host.style_world_shadow_scope_materializations_for_test(),
        shadow_scopes + 1,
        "Shadow A must update without materializing Shadow B"
    );
}

#[test]
fn stylesheet_resource_manifest_reuses_current_world_and_tracks_revisions() {
    let mut vm = new_storage_test_vm("https://style-resource-manifest.test/document.html");
    vm.eval(
        r#"
const style = document.createElement('style');
style.id = 'resource-sheet';
style.textContent = '@font-face { font-family: First; src: url(font-a.woff2); }';
(document.head || document.documentElement || document).appendChild(style);
"#,
    )
    .expect("resource stylesheet fixture should initialize");
    let root = vm
        ._context_host
        .borrow()
        .dom_host()
        .document_element_handle()
        .expect("fixture should retain a document element");

    let first = crate::document_runtime::DocumentRuntime::current_stylesheet_resources(
        &vm._context_host.borrow(),
        root,
    )
    .expect("the first observation should publish a resource manifest");
    assert_eq!(first.web_fonts().len(), 1);
    assert_eq!(
        first.web_fonts()[0]
            .request_url()
            .expect("URL-backed font fixture")
            .as_str(),
        "https://style-resource-manifest.test/font-a.woff2"
    );
    let update_materializations_after_first = vm
        ._context_host
        .borrow()
        .style_world_update_materializations_for_test();

    let clean = crate::document_runtime::DocumentRuntime::current_stylesheet_resources(
        &vm._context_host.borrow(),
        root,
    )
    .expect("a clean observation should reuse the resource manifest");
    assert_eq!(clean.generation(), first.generation());
    assert_eq!(
        vm._context_host
            .borrow()
            .style_world_update_materializations_for_test(),
        update_materializations_after_first,
        "a clean resource observation must not materialize a style-world update"
    );

    vm.eval(
        "document.getElementById('resource-sheet').textContent = \
         '@font-face { font-family: Second; src: url(font-b.woff2); }'",
    )
    .expect("resource stylesheet should mutate");
    let revised = crate::document_runtime::DocumentRuntime::current_stylesheet_resources(
        &vm._context_host.borrow(),
        root,
    )
    .expect("the revised observation should publish a resource manifest");
    assert_ne!(revised.generation(), first.generation());
    assert_eq!(revised.web_fonts().len(), 1);
    assert_eq!(
        revised.web_fonts()[0]
            .request_url()
            .expect("URL-backed font fixture")
            .as_str(),
        "https://style-resource-manifest.test/font-b.woff2"
    );
    assert_eq!(
        vm._context_host
            .borrow()
            .style_world_update_materializations_for_test(),
        update_materializations_after_first + 1,
        "one stylesheet revision should materialize one incremental world update"
    );
}

#[test]
fn disconnected_element_computed_style_returns_empty_without_caching() {
    let mut vm = new_storage_test_vm("https://disconnected-computed-style.test/page.html");
    let document = vm.document_handle_for_test();
    let initial_cache_count = vm.computed_style_cache_entry_count_for_document_for_test(document);

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const style = document.createElement('style');
  style.textContent = 'div { color: rgb(9, 10, 11); --active-token: active; }';
  head.appendChild(style);

  const detached = document.createElement('div');
  detached.setAttribute('style', 'color: rgb(1, 2, 3); background-image: url(./local.png)');
  const computed = getComputedStyle(detached);
  return JSON.stringify({
    color: computed.getPropertyValue('color'),
    display: computed.getPropertyValue('display'),
    backgroundImage: computed.getPropertyValue('background-image'),
    custom: computed.getPropertyValue('--active-token'),
    length: computed.length,
    cssText: computed.cssText
  });
})()
"#,
        )
        .expect("disconnected computed style should evaluate");

    assert_eq!(
        result,
        r#"{"color":"","display":"","backgroundImage":"","custom":"","length":0,"cssText":""}"#
    );
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        initial_cache_count
    );
}

#[test]
fn detached_document_computed_style_does_not_use_active_document_context() {
    let mut vm = new_storage_test_vm("https://detached-doc-computed-style.test/page.html");
    let document = vm.document_handle_for_test();
    let initial_cache_count = vm.computed_style_cache_entry_count_for_document_for_test(document);

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const base = document.createElement('base');
  base.href = 'https://detached-doc-computed-style.test/active-base/';
  head.appendChild(base);
  const style = document.createElement('style');
  style.textContent = '#probe { color: rgb(7, 8, 9); background-image: url(active.png); --active-token: active; }';
  head.appendChild(style);

  const detachedDoc = document.implementation.createHTMLDocument('');
  const target = detachedDoc.createElement('div');
  target.id = 'probe';
  target.setAttribute('style', 'color: rgb(1, 2, 3); background-image: url(detached.png); --local-token: local;');
  detachedDoc.body.appendChild(target);
  const computed = getComputedStyle(target);
  return JSON.stringify({
    color: computed.getPropertyValue('color'),
    backgroundImage: computed.getPropertyValue('background-image'),
    activeCustom: computed.getPropertyValue('--active-token'),
    localCustom: computed.getPropertyValue('--local-token'),
    length: computed.length
  });
})()
"#,
        )
        .expect("detached document computed style should evaluate");

    assert_eq!(
        result,
        r#"{"color":"","backgroundImage":"","activeCustom":"","localCustom":"","length":0}"#
    );
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        initial_cache_count
    );
}

#[test]
fn adopted_detached_document_node_reenters_and_leaves_active_style_context() {
    let mut vm = new_storage_test_vm("https://adopted-detached-computed-style.test/page.html");
    let document = vm.document_handle_for_test();

    let before = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '#adopted-target { color: rgb(30, 31, 32); --active-token: active; }';
  head.appendChild(style);

  globalThis.__adoptedDetachedDocument = document.implementation.createHTMLDocument('');
  globalThis.__adoptedDetachedTarget = globalThis.__adoptedDetachedDocument.createElement('div');
  globalThis.__adoptedDetachedTarget.id = 'adopted-target';
  globalThis.__adoptedDetachedTarget.setAttribute('style', '--local-token: local;');
  globalThis.__adoptedDetachedDocument.body.appendChild(globalThis.__adoptedDetachedTarget);
  const detached = getComputedStyle(globalThis.__adoptedDetachedTarget);
  const detachedColor = detached.color;
  const detachedLength = detached.length;

  document.adoptNode(globalThis.__adoptedDetachedTarget);
  body.appendChild(globalThis.__adoptedDetachedTarget);
  const active = getComputedStyle(globalThis.__adoptedDetachedTarget);
  globalThis.__adoptedDetachedHeldStyle = active;
  return JSON.stringify({
    detachedColor,
    detachedLength,
    activeColor: active.color,
    activeCustom: active.getPropertyValue('--active-token'),
    ownerIsActive: globalThis.__adoptedDetachedTarget.ownerDocument === document
  });
})()
"#,
        )
        .expect("adopted detached computed style setup should evaluate");

    assert_eq!(
        before,
        r#"{"detachedColor":"","detachedLength":0,"activeColor":"rgb(30, 31, 32)","activeCustom":"active","ownerIsActive":true}"#
    );
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let after = vm
        .eval(
            r#"
(() => {
  globalThis.__adoptedDetachedDocument.adoptNode(globalThis.__adoptedDetachedTarget);
  globalThis.__adoptedDetachedDocument.body.appendChild(globalThis.__adoptedDetachedTarget);
  const detached = getComputedStyle(globalThis.__adoptedDetachedTarget);
  const held = globalThis.__adoptedDetachedHeldStyle;
  const ownerIsDetached =
    globalThis.__adoptedDetachedTarget.ownerDocument === globalThis.__adoptedDetachedDocument;
  delete globalThis.__adoptedDetachedTarget;
  delete globalThis.__adoptedDetachedDocument;
  delete globalThis.__adoptedDetachedHeldStyle;
  return JSON.stringify({
    color: detached.color,
    activeCustom: detached.getPropertyValue('--active-token'),
    localCustom: detached.getPropertyValue('--local-token'),
    length: detached.length,
    heldColor: held.color,
    heldLength: held.length,
    ownerIsDetached
  });
})()
"#,
        )
        .expect("adopted node returning to detached document should evaluate");

    assert_eq!(
        after,
        r#"{"color":"","activeCustom":"","localCustom":"","length":0,"heldColor":"","heldLength":0,"ownerIsDetached":true}"#
    );
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        0
    );
}

#[test]
fn removed_element_computed_style_is_empty_until_reattached() {
    let mut vm = new_storage_test_vm("https://removed-computed-style-cache.test/page.html");
    let document = vm.document_handle_for_test();

    let connected = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '#target { color: rgb(11, 12, 13); }';
  head.appendChild(style);
  globalThis.__removedStyleTarget = document.createElement('div');
  globalThis.__removedStyleTarget.id = 'target';
  body.appendChild(globalThis.__removedStyleTarget);
  return getComputedStyle(globalThis.__removedStyleTarget).color;
})()
"#,
        )
        .expect("removed computed style setup should evaluate");

    assert_eq!(connected, "rgb(11, 12, 13)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let removed = vm
        .eval(
            r#"
(() => {
  globalThis.__removedStyleTarget.remove();
  const computed = getComputedStyle(globalThis.__removedStyleTarget);
  return `${computed.color}|${computed.length}`;
})()
"#,
        )
        .expect("removed computed style should evaluate");

    assert_eq!(removed, "|0");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        0
    );

    let reattached = vm
        .eval(
            r#"
(() => {
  (document.body || document.documentElement || document).appendChild(globalThis.__removedStyleTarget);
  const value = getComputedStyle(globalThis.__removedStyleTarget).color;
  delete globalThis.__removedStyleTarget;
  return value;
})()
"#,
        )
        .expect("reattached computed style should evaluate");

    assert_eq!(reattached, "rgb(11, 12, 13)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );
}

#[test]
fn get_computed_style_wrapper_creation_drains_pending_style_invalidations() {
    let mut vm = new_storage_test_vm("https://computed-style-wrapper-drain.test/");
    let document = vm.document_handle_for_test();

    let initial = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '.active { color: rgb(10, 20, 30); }';
  head.appendChild(style);
  globalThis.__wrapperDrainTarget = document.createElement('div');
  body.appendChild(globalThis.__wrapperDrainTarget);
  return getComputedStyle(globalThis.__wrapperDrainTarget).color;
})()
"#,
        )
        .expect("computed style wrapper drain setup should evaluate");

    assert_eq!(initial, "rgb(0, 0, 0)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let wrapped = vm
        .eval(
            r#"
(() => {
  globalThis.__wrapperDrainTarget.setAttribute('class', 'active');
  globalThis.__wrapperDrainComputed = getComputedStyle(globalThis.__wrapperDrainTarget);
  return 'wrapped';
})()
"#,
        )
        .expect("computed style wrapper creation should evaluate");

    assert_eq!(wrapped, "wrapped");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        0
    );

    let resolved = vm
        .eval(
            r#"
(() => {
  const color = globalThis.__wrapperDrainComputed.color;
  delete globalThis.__wrapperDrainComputed;
  delete globalThis.__wrapperDrainTarget;
  return color;
})()
"#,
        )
        .expect("held computed style should resolve after wrapper drain");

    assert_eq!(resolved, "rgb(10, 20, 30)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );
}

#[test]
fn runtime_eval_turn_drains_pending_style_invalidations_without_computed_style_read() {
    let mut vm = new_storage_test_vm("https://runtime-evaluate-style-invalidation-drain.test/");
    let document = vm.document_handle_for_test();

    let initial = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '.active { color: rgb(40, 50, 60); }';
  head.appendChild(style);
  globalThis.__runtimeEvalDrainTarget = document.createElement('div');
  body.appendChild(globalThis.__runtimeEvalDrainTarget);
  return getComputedStyle(globalThis.__runtimeEvalDrainTarget).color;
})()
"#,
        )
        .expect("runtime evaluate style drain setup should evaluate");

    assert_eq!(initial, "rgb(0, 0, 0)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let mutated = vm
        .eval(
            r#"
(() => {
  globalThis.__runtimeEvalDrainTarget.className = 'active';
  return 'mutated';
})()
"#,
        )
        .expect("runtime evaluate style mutation should evaluate");

    assert_eq!(mutated, "mutated");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        0
    );

    let resolved = vm
        .eval(
            r#"
(() => {
  const color = getComputedStyle(globalThis.__runtimeEvalDrainTarget).color;
  delete globalThis.__runtimeEvalDrainTarget;
  return color;
})()
"#,
        )
        .expect("runtime evaluate drained style should resolve");

    assert_eq!(resolved, "rgb(40, 50, 60)");
}

#[test]
fn isolated_runtime_eval_turn_drains_pending_style_invalidations_without_computed_style_read() {
    let mut vm =
        new_storage_test_vm("https://isolated-runtime-evaluate-style-invalidation-drain.test/");
    let document = vm.document_handle_for_test();

    let initial = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '.active { color: rgb(50, 60, 70); }';
  head.appendChild(style);
  const target = document.createElement('div');
  target.id = 'isolated-runtime-eval-drain-target';
  body.appendChild(target);
  return getComputedStyle(target).color;
})()
"#,
        )
        .expect("isolated runtime evaluate style drain setup should evaluate");

    assert_eq!(initial, "rgb(0, 0, 0)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let context_id = vm
        .create_isolated_world("style-drain-test", false)
        .expect("isolated world should be created");
    let mutated = vm
        .eval_in_isolated_context(
            context_id,
            r#"
(() => {
  document.getElementById('isolated-runtime-eval-drain-target').className = 'active';
  return 'mutated';
})()
"#,
        )
        .expect("isolated runtime evaluate style mutation should evaluate");

    assert_eq!(mutated, "mutated");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        0
    );
}

#[test]
fn isolated_runtime_exec_turn_drains_pending_style_invalidations_without_computed_style_read() {
    let mut vm =
        new_storage_test_vm("https://isolated-runtime-exec-style-invalidation-drain.test/");
    let document = vm.document_handle_for_test();

    let initial = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '.active { color: rgb(70, 80, 90); }';
  head.appendChild(style);
  const target = document.createElement('div');
  target.id = 'isolated-runtime-exec-drain-target';
  body.appendChild(target);
  return getComputedStyle(target).color;
})()
"#,
        )
        .expect("isolated runtime exec style drain setup should evaluate");

    assert_eq!(initial, "rgb(0, 0, 0)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let context_id = vm
        .create_isolated_world("style-exec-drain-test", false)
        .expect("isolated world should be created");
    vm.exec_in_execution_context(
        context_id,
        r#"
document.getElementById('isolated-runtime-exec-drain-target').className = 'active';
"#,
    )
    .expect("isolated runtime exec style mutation should execute");

    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        0
    );
}

#[cfg(feature = "devtools")]
#[test]
fn document_start_run_immediately_drains_pending_style_invalidations_without_computed_style_read() {
    let mut vm = new_storage_test_vm("https://document-start-run-immediately-style-drain.test/");
    let document = vm.document_handle_for_test();

    let initial = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '.active { color: rgb(80, 90, 100); }';
  head.appendChild(style);
  globalThis.__runImmediatelyDrainTarget = document.createElement('div');
  body.appendChild(globalThis.__runImmediatelyDrainTarget);
  return getComputedStyle(globalThis.__runImmediatelyDrainTarget).color;
})()
"#,
        )
        .expect("run-immediately style drain setup should evaluate");

    assert_eq!(initial, "rgb(0, 0, 0)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    let result = vm
        .run_document_start_script_now(&crate::DocumentStartScript {
            registry_key: None,
            devtools_session: None,
            source: "globalThis.__runImmediatelyDrainTarget.className = 'active';".to_owned(),
            world_name: None,
            has_bidi_channel_argument: false,
            bidi_channel_handoffs: Vec::new(),
        })
        .expect("run-immediately document-start script should execute");
    assert_eq!(result, None);

    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        0
    );
}

#[test]
fn child_default_held_computed_style_reflects_class_mutation() {
    let mut vm = new_storage_test_vm("https://child-held-computed-probe.test/");

    let created = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const frame = document.createElement('iframe');
  frame.id = 'child-held-style-frame';
  body.appendChild(frame);
  return 'created';
})()
"#,
        )
        .expect("child frame setup should evaluate");
    assert_eq!(created, "created");

    vm.drain_pending_child_frame_work_for_test();
    let child_context_id =
        materialize_single_child_default_realm_for_test(&mut vm, "child held computed-style setup");
    let child_document = child_document_handle_for_frame_id(&vm, "child-held-style-frame");

    let initial = vm
        .eval_in_child_default_context(
            child_context_id,
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '.active { color: rgb(60, 70, 80); }';
  head.appendChild(style);
  globalThis.__childHeldStyleTarget = document.createElement('div');
  body.appendChild(globalThis.__childHeldStyleTarget);
  globalThis.__childHeldStyle = getComputedStyle(globalThis.__childHeldStyleTarget);
  return globalThis.__childHeldStyle.color;
})()
"#,
        )
        .expect("child held style setup should evaluate");
    assert_eq!(initial, "rgb(0, 0, 0)");
    assert_eq!(
        computed_style_cache_entry_count_for_document(&vm, child_document),
        1
    );

    let mutated = vm
        .eval_in_child_default_context(
            child_context_id,
            r#"
(() => {
  globalThis.__childHeldStyleTarget.className = 'active';
  return 'mutated';
})()
"#,
        )
        .expect("child held style mutation should evaluate");
    assert_eq!(mutated, "mutated");
    assert_eq!(
        computed_style_cache_entry_count_for_document(&vm, child_document),
        0
    );

    let after = vm
        .eval_in_child_default_context(
            child_context_id,
            r#"
(() => globalThis.__childHeldStyle.color)()
"#,
        )
        .expect("child held style readback should evaluate");
    assert_eq!(after, "rgb(60, 70, 80)");
    assert_eq!(
        computed_style_cache_entry_count_for_document(&vm, child_document),
        1
    );
}

#[tokio::test]
async fn host_task_turn_drains_pending_style_invalidations_without_computed_style_read() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_test_vm_with_loader(
        "https://host-task-style-invalidation-drain.test/",
        &loader,
    );
    let document = vm.document_handle_for_test();

    let initial = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '.active { color: rgb(20, 30, 40); }';
  head.appendChild(style);
  globalThis.__hostTaskDrainTarget = document.createElement('div');
  body.appendChild(globalThis.__hostTaskDrainTarget);
  return getComputedStyle(globalThis.__hostTaskDrainTarget).color;
})()
"#,
        )
        .expect("host task style drain setup should evaluate");

    assert_eq!(initial, "rgb(0, 0, 0)");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    vm.eval(
        r#"
setTimeout(() => {
  globalThis.__hostTaskDrainTarget.className = 'active';
}, 0);
'queued';
"#,
    )
    .expect("host task style mutation should queue");
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        1
    );

    assert!(
        vm.apply_next_connected_style_event_body_for_test(),
        "the inline setup stylesheet queues its own event body before the timer"
    );
    assert!(
        vm.run_next_due_timer_callback_for_test(&loader)
            .await
            .expect("exact timer task should run")
    );
    assert_eq!(
        vm.computed_style_cache_entry_count_for_document_for_test(document),
        0
    );

    let resolved = vm
        .eval(
            r#"
(() => {
  const color = getComputedStyle(globalThis.__hostTaskDrainTarget).color;
  delete globalThis.__hostTaskDrainTarget;
  return color;
})()
"#,
        )
        .expect("host task drained style should resolve");

    assert_eq!(resolved, "rgb(20, 30, 40)");
}

#[test]
fn focus_without_focus_selectors_preserves_computed_style_cache() {
    let mut vm = new_storage_test_vm("https://focus-style-cache-no-selector.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = '#outside { color: rgb(1, 2, 3); } #target { color: rgb(4, 5, 6); }';
  head.appendChild(style);

  const outside = document.createElement('div');
  outside.id = 'outside';
  const target = document.createElement('button');
  target.id = 'target';
  body.append(outside, target);
  globalThis.__focusNoSelectorTarget = target;

  return [
    getComputedStyle(outside).color,
    getComputedStyle(target).color
  ].join('|');
})()
"#,
        )
        .expect("focus no-selector style setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)|rgb(4, 5, 6)");
    let generation_before_focus =
        vm.computed_style_cache_generation_for_document_for_test(document);
    let cache_count_before_focus =
        vm.computed_style_cache_entry_count_for_document_for_test(document);

    let focused = vm
        .eval(
            r#"
(() => {
  globalThis.__focusNoSelectorTarget.focus();
  const active = document.activeElement === globalThis.__focusNoSelectorTarget;
  delete globalThis.__focusNoSelectorTarget;
  return String(active);
})()
"#,
        )
        .expect("focus no-selector mutation should evaluate");

    assert_eq!(focused, "true");
    assert_eq!(
        vm.computed_style_cache_generation_for_document_for_test(document),
        generation_before_focus
    );
    let cache_count_after_focus =
        vm.computed_style_cache_entry_count_for_document_for_test(document);
    assert!(
        cache_count_after_focus >= cache_count_before_focus,
        "focus without author focus selectors should not clear existing computed cache entries"
    );
}

#[test]
fn focus_dependent_selector_invalidates_computed_style_cache() {
    let mut vm = new_storage_test_vm("https://focus-style-cache-selector.test/");
    let document = vm.document_handle_for_test();

    let setup = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const head = document.head || root.appendChild(document.createElement('head'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const style = document.createElement('style');
  style.textContent = [
    '#sibling { color: rgb(1, 2, 3); }',
    '#target:focus + #sibling { color: rgb(4, 5, 6); }'
  ].join('\n');
  head.appendChild(style);

  const target = document.createElement('button');
  target.id = 'target';
  const sibling = document.createElement('div');
  sibling.id = 'sibling';
  body.append(target, sibling);
  globalThis.__focusSelectorTarget = target;
  globalThis.__focusSelectorSiblingStyle = getComputedStyle(sibling);
  return globalThis.__focusSelectorSiblingStyle.color;
})()
"#,
        )
        .expect("focus selector style setup should evaluate");

    assert_eq!(setup, "rgb(1, 2, 3)");
    let generation_before_focus =
        vm.computed_style_cache_generation_for_document_for_test(document);

    let focused = vm
        .eval(
            r#"
(() => {
  globalThis.__focusSelectorTarget.focus();
  const color = globalThis.__focusSelectorSiblingStyle.color;
  delete globalThis.__focusSelectorTarget;
  delete globalThis.__focusSelectorSiblingStyle;
  return color;
})()
"#,
        )
        .expect("focus selector mutation should evaluate");

    assert_eq!(focused, "rgb(4, 5, 6)");
    assert_eq!(
        vm.computed_style_cache_generation_for_document_for_test(document),
        generation_before_focus,
        "targeted focus invalidation should not bump the retained style generation"
    );
}
