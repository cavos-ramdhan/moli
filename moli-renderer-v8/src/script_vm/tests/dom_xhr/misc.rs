use super::*;

#[test]
fn current_script_is_null_while_script_remains_in_shadow_tree() {
    let mut vm = new_storage_test_vm("https://shadow-current-script.test/");
    vm.exec(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  window.__shadowCurrentScriptProbe = {};
  const host = document.createElement('div');
  host.id = 'shadow-host';
  const root = host.attachShadow({ mode: 'open' });
  const script = document.createElement('script');
  script.id = 'shadow-script';
  window.__shadowCurrentScriptProbe.script = script;
  root.appendChild(script);
  document.body.appendChild(host);
})()
"#,
        None,
    )
    .expect("shadow script setup should run");

    vm.exec(
        r#"
(() => {
  const outer = document.createElement('script');
  outer.id = 'outer-script';
  document.body.appendChild(outer);
})()
"#,
        None,
    )
    .expect("outer script placeholder should be inserted");
    let outer = vm
        .document_runtime
        .dom_host()
        .element_handle_by_id("outer-script")
        .expect("outer script handle");
    vm.document_runtime
        .set_current_script_context(CurrentScriptContextSpec {
            handle: Some(outer),
            parser_write_insertion_point_active: false,
            parser_bridge: None,
        });
    vm.exec(
        r#"
(() => {
  const host = document.createElement('div');
  const root = host.attachShadow({ mode: 'open' });
  const script = document.createElement('script');
  script.textContent = `
    window.__inlineShadowCurrentScript =
      document.currentScript === null ? 'null' : document.currentScript.id;
  `;
  root.appendChild(script);
  document.body.appendChild(host);
  window.__outerCurrentScriptAfterShadowAppend = document.currentScript && document.currentScript.id;
})()
"#,
        None,
    )
    .expect("inline shadow script should execute");
    vm.document_runtime.clear_current_script_handle();
    assert_eq!(
        vm.eval(
            "[window.__inlineShadowCurrentScript, window.__outerCurrentScriptAfterShadowAppend].join('|')"
        )
        .expect("inline shadow currentScript result should be readable"),
        "null|outer-script"
    );

    let host = vm
        .document_runtime
        .dom_host()
        .element_handle_by_id("shadow-host")
        .expect("shadow host handle");
    let shadow_root = vm
        .document_runtime
        .dom_host()
        .shadow_root_handle(host)
        .expect("shadow root handle");
    let script = vm
        .document_runtime
        .dom_host()
        .node(shadow_root)
        .and_then(Node::first_child)
        .expect("shadow script handle");
    vm.document_runtime
        .set_current_script_context(CurrentScriptContextSpec {
            handle: Some(script),
            parser_write_insertion_point_active: false,
            parser_bridge: None,
        });
    assert_eq!(
        vm.eval("String(document.currentScript)")
            .expect("currentScript should be readable"),
        "null"
    );
    vm.document_runtime.clear_current_script_handle();

    vm.exec("window.__shadowCurrentScriptProbe.script.remove()", None)
        .expect("shadow script should be removable");
    vm.document_runtime
        .set_current_script_context(CurrentScriptContextSpec {
            handle: Some(script),
            parser_write_insertion_point_active: false,
            parser_bridge: None,
        });
    assert_eq!(
        vm.eval("document.currentScript && document.currentScript.id")
            .expect("removed currentScript should be visible"),
        "shadow-script"
    );
    vm.document_runtime.clear_current_script_handle();
}

#[test]
fn window_status_uses_native_accessors_and_preserves_dom_strings() {
    let mut vm = new_parsed_test_vm("https://window-status.test/", "<!doctype html><body>");
    vm.eval("globalThis.frame = document.body.appendChild(document.createElement('iframe'))")
        .unwrap();
    materialize_single_child_default_realm_for_test(&mut vm, "Window.status child Realm");
    assert_eq!(
        vm.eval(
            r#"(() => {
      const check = (value, label) => { if (!value) throw new Error(label); };
      const other = frame.contentWindow;
      const descriptor = Object.getOwnPropertyDescriptor(other, 'status');
      check(typeof descriptor.get === 'function' && typeof descriptor.set === 'function' &&
        descriptor.enumerable && descriptor.configurable && !('value' in descriptor), 'descriptor');
      check(status === '' && other.status === '', 'defaults');
      status = 'parent';
      descriptor.set.call(other, '\ud800');
      check(other.status === '\ud800' && status === 'parent', 'separate UTF-16 state');
      descriptor.set.call(self, null);
      check(status === 'null', 'borrowed setter conversion');
      let conversions = 0;
      const value = {toString() { conversions++; return 'converted'; }};
      for (const receiver of [{}, Object.create(other), new Proxy(other, {})]) {
        let error;
        try { descriptor.set.call(receiver, value); } catch (caught) { error = caught; }
        check(error instanceof other.TypeError, 'callee realm receiver error');
      }
      check(conversions === 0, 'validation before conversion');
      const sentinel = {};
      let error;
      try { other.status = {toString() { throw sentinel; }}; } catch (caught) { error = caught; }
      check(error === sentinel && other.status === '\ud800', 'conversion exception');
      descriptor.set.call(null, 'child');
      check(descriptor.get.call(undefined) === 'child', 'global interface receiver');
      frame.remove();
      return true;
    })()"#
        )
        .expect("Window.status fixture should evaluate"),
        "true"
    );
}

#[test]
fn cross_realm_window_members_apply_global_interface_receiver_semantics() {
    let mut vm = new_storage_test_vm("https://window-global-receiver.test/");

    vm.eval(
        r#"
(() => {
  const root = document.documentElement ||
    document.appendChild(document.createElement("html"));
  const body = document.body || root.appendChild(document.createElement("body"));
  const frame = document.createElement("iframe");
  frame.id = "global-receiver-frame";
  frame.name = "dummy";
  body.appendChild(frame);
})()
"#,
    )
    .expect("cross-realm Window receiver child frame should be created");
    materialize_single_child_default_realm_for_test(
        &mut vm,
        "cross-realm Window receiver child Realm",
    );

    let result = vm
        .eval(
            r#"
(() => {
  const frame = document.getElementById("global-receiver-frame");
  const other = frame.contentWindow;
  const notWindow = Object.create(Object.getPrototypeOf(other));
  const throwsOtherTypeError = callback => {
    try {
      callback();
      return false;
    } catch (error) {
      return error instanceof other.TypeError && !(error instanceof TypeError);
    }
  };

  const invalidGetters = [
    () => { Object.create(other).window; },
    () => Object.getOwnPropertyDescriptor(other, "history").get.call(notWindow),
    () => Reflect.get(other, "screen", notWindow),
    () => new Proxy(other, {}).onclick
  ].every(throwsOtherTypeError);

  let conversions = 0;
  const nameValue = {toString() {conversions++; return "ignored";}};
  const timerValue = {valueOf() {conversions++; return 0;}};
  const invalidSetters = [
    () => { Object.create(other).name = nameValue; },
    () => Object.getOwnPropertyDescriptor(other, "status").set.call(notWindow, "ignored"),
    () => Reflect.set(other, "parent", window, notWindow),
    () => { new Proxy(other, {}).location = location; }
  ].every(throwsOtherTypeError);

  const invalidOperations = [
    () => Object.create(other).focus(),
    () => other.clearInterval.call(notWindow, timerValue),
    () => Reflect.apply(other.blur, notWindow, []),
    () => new Proxy(other, {}).removeEventListener("foo", () => {})
  ].every(throwsOtherTypeError);

  const nameGetter = Object.getOwnPropertyDescriptor(other, "name").get;
  const statusDescriptor = Object.getOwnPropertyDescriptor(other, "status");
  const nullGetters =
    Reflect.get(other, "self", null) === other &&
    Reflect.get(other, "document", undefined) === other.document &&
    nameGetter.call(null) === "dummy";

  const newSelf = {};
  const nullSetters =
    Reflect.set(other, "self", newSelf, null) &&
    Reflect.set(other, "name", "newName", undefined);
  statusDescriptor.set.call(null, "ready");

  const extractedFocus = other.focus;
  extractedFocus();

  let caughtEvent;
  const eventListener = event => {
    caughtEvent = event;
  };
  other.addEventListener.call(null, "global-receiver", eventListener);
  const dispatchedEvent = new other.Event("global-receiver");
  const extractedDispatch = other.dispatchEvent;
  const dispatchResult = extractedDispatch(dispatchedEvent);
  const focusedChild = document.activeElement === frame;
  frame.remove();
  let detachedCleanup = true;
  try {
    other.removeEventListener("global-receiver", eventListener);
  } catch (error) {
    detachedCleanup = false;
  }

  return [
    invalidGetters,
    invalidSetters,
    invalidOperations && conversions === 0,
    nullGetters,
    nullSetters,
    other.self === newSelf,
    other.name === "newName",
    statusDescriptor.get.call(null) === "ready",
    focusedChild,
    dispatchResult,
    caughtEvent === dispatchedEvent,
    detachedCleanup
  ].join("|");
})()
"#,
        )
        .expect("cross-realm Window receiver semantics should evaluate");

    assert_eq!(
        result,
        std::iter::repeat_n("true", 12)
            .collect::<Vec<_>>()
            .join("|")
    );
}

#[cfg(feature = "devtools")]
#[test]
fn child_document_content_type_uses_resource_mime() {
    let mut vm = new_storage_test_vm("https://child-content-type.test/");
    vm.eval(r#"
        const root = document.documentElement || document.appendChild(document.createElement('html'));
        const body = document.body || root.appendChild(document.createElement('body'));
        for (const [id, src] of [
          ['html', 'data:text/html;charset=utf-8,<p>ok</p>'],
          ['image', 'data:image/png;base64,AA==']
        ]) {
          body.appendChild(Object.assign(document.createElement('iframe'), {id, src}));
        }
        'created'
    "#).unwrap();
    vm.drain_pending_child_frame_work_for_test();
    let frames = vm.child_browsing_context_frame_tree_snapshot();
    let mut content_types = Vec::new();
    for id in ["html", "image"] {
        let frame = frames
            .iter()
            .find(|frame| frame.owner_element_id.as_deref() == Some(id))
            .unwrap();
        // These data URLs have opaque origins. Inspect their own Document in
        // an isolated world rather than exposing it through the parent page.
        let world = vm
            .create_isolated_world_for_frame(&frame.frame_id, "mime-probe", false)
            .unwrap();
        content_types.push(
            vm.eval_in_isolated_context(world, "document.contentType")
                .unwrap(),
        );
    }
    assert_eq!(content_types, ["text/html", "image/png"]);
    assert_eq!(vm.eval("document.getElementById('html').contentDocument === null && document.getElementById('image').contentDocument === null").unwrap(), "true");
}

#[test]
fn child_plain_text_document_uses_pre_and_standards_mode() {
    let mut vm = new_storage_test_vm("https://child-plain-text-document.test/");

    vm.eval(
        r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const frame = document.createElement('iframe');
  frame.id = 'plain';
  frame.src = 'data:text/plain,%0Aalpha%3Cb%3E%26amp%3B%3C%2Fb%3E%0D%0Abeta';
  body.appendChild(frame);
})()
"#,
    )
    .expect("plain-text child document setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();
    let child_context_id = vm
        .live_child_default_runtime_realm_inventory()
        .into_iter()
        .map(|realm| realm.context_id)
        .next()
        .expect("plain-text child default realm should materialize");

    let result = vm
        .eval_in_child_default_context(
            child_context_id,
            r#"
(() => {
  const doc = document;
  const pre = doc.body.firstChild;
  return [
    doc.compatMode,
    doc.contentType,
    doc.doctype === null,
    doc.childNodes.length,
    doc.documentElement.children.length,
    doc.head.tagName,
    doc.body.tagName,
    doc.body.childNodes.length,
    pre.tagName,
    pre.children.length,
    pre.firstChild.data
  ].join('|');
})()
"#,
        )
        .expect("plain-text child document should evaluate");

    assert_eq!(
        result,
        "CSS1Compat|text/plain|true|1|2|HEAD|BODY|1|PRE|0|\nalpha<b>&amp;</b>\nbeta"
    );
}

#[test]
fn node_move_before_updates_shadow_flat_tree_geometry() {
    let mut vm = new_storage_test_vm("https://node-move-before-shadow-geometry.test/");

    let result = eval_with_layout_publications(
        &mut vm,
        r#"
(function* () {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.head) {
    document.documentElement.appendChild(document.createElement('head'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }

  const host = document.createElement('div');
  const shadow = host.attachShadow({ mode: 'open' });
  shadow.innerHTML = '<div><div style="display: none;"><slot></slot></div></div>';
  const span = document.createElement('span');
  span.textContent = 'Text in light DOM';
  document.body.append(host, span);
  yield; // Publish this scene before reading its geometry.
const beforeSlotWidth = span.getBoundingClientRect().width;
  host.moveBefore(span, null);
  yield; // Publish this scene before reading its geometry.
const afterSlotWidth = span.getBoundingClientRect().width;

  const style = document.createElement('style');
  style.textContent = `
    section { position: relative; }
    #item { position: absolute; inset: 0; }
    #section1 { width: 200px; height: 200px; }
    #section2 { width: 300px; height: 300px; }
  `;
  document.head.appendChild(style);
  const section1 = document.createElement('section');
  section1.id = 'section1';
  const section2 = document.createElement('section');
  section2.id = 'section2';
  const item = document.createElement('div');
  item.id = 'item';
  section1.appendChild(item);
  document.body.append(section1, section2);
  const itemShadow = item.attachShadow({ mode: 'open' });
  itemShadow.innerHTML = `
    <style>div { position: absolute; inset: 0; }</style>
    <div></div>
  `;
  section2.moveBefore(item, null);
  yield; // Publish this scene before reading its geometry.
const innerWidth = itemShadow.querySelector('div').getBoundingClientRect().width;
  return [
    beforeSlotWidth > 0,
    afterSlotWidth,
    section2.getBoundingClientRect().width,
    item.getBoundingClientRect().width,
    innerWidth
  ].join('|');
})()
"#,
    )
    .expect("moveBefore shadow flat-tree geometry should evaluate");

    assert_eq!(result, "true|0|300|300|300");
}

#[test]
fn offset_parent_and_offsets_cross_shadow_scopes_like_chromium() {
    let mut vm = new_rendered_test_vm(
        "https://shadow-offset-parent.test/",
        r#"<html><body><div id="container" style="position: relative"></div></body></html>"#,
    );

    let result = eval_with_layout_publications(&mut vm,
            r#"
(function* () {
  const container = document.getElementById('container');

  const internalHost = document.createElement('div');
  container.appendChild(internalHost);
  const internalShadow = internalHost.attachShadow({ mode: 'open' });
  internalShadow.innerHTML =
    '<div id="relativeParent" style="position: relative; padding-left: 100px; padding-top: 70px;">' +
      '<div id="target"></div>' +
    '</div>';
  const relativeParent = internalShadow.getElementById('relativeParent');
  const internalTarget = internalShadow.getElementById('target');
  yield; // Publish this scene before reading its geometry.
const internalResult = [
    internalTarget.offsetParent === relativeParent,
    internalTarget.offsetLeft,
    internalTarget.offsetTop
  ];

  container.innerHTML = '';
  const slottedHost = document.createElement('div');
  slottedHost.innerHTML = '<div id="target"></div>';
  container.appendChild(slottedHost);
  const slottedShadow = slottedHost.attachShadow({ mode: 'open' });
  slottedShadow.innerHTML =
    '<div style="position: relative; padding-left: 85px; padding-top: 45px;">' +
      '<slot></slot>' +
    '</div>';
  const slottedTarget = slottedHost.querySelector('#target');
  yield; // Publish this scene before reading its geometry.
const slottedResult = [
    slottedTarget.offsetParent === container,
    slottedTarget.offsetLeft,
    slottedTarget.offsetTop
  ];

  container.innerHTML = '';
  const fixedHost = document.createElement('div');
  fixedHost.innerHTML = '<div id="target"></div>';
  container.appendChild(fixedHost);
  const fixedShadow = fixedHost.attachShadow({ mode: 'open' });
  fixedShadow.innerHTML =
    '<div id="fixed" style="position: fixed; padding-left: 85px; padding-top: 45px;">' +
      '<slot></slot>' +
    '</div>';
  const fixedTarget = fixedHost.querySelector('#target');
  const fixed = fixedShadow.getElementById('fixed');
  yield; // Publish this scene before reading its geometry.
const fixedResult = [
    fixedTarget.offsetParent === null,
    fixedTarget.offsetLeft,
    85 + fixed.offsetLeft,
    fixedTarget.offsetTop,
    45 + fixed.offsetTop
  ];

  container.innerHTML = '';
  const transformedFixedHost = document.createElement('div');
  transformedFixedHost.innerHTML = '<div id="target" style="position: fixed;"></div>';
  container.appendChild(transformedFixedHost);
  const transformedFixedShadow = transformedFixedHost.attachShadow({ mode: 'open' });
  transformedFixedShadow.innerHTML =
    '<div style="transform: translate(10px, 10px);" id="wrapper">' +
      '<div style="position: fixed; padding-left: 85px; padding-top: 45px;">' +
        '<slot></slot>' +
      '</div>' +
    '</div>';
  const transformedFixedTarget = transformedFixedHost.querySelector('#target');
  yield; // Publish this scene before reading its geometry.
const transformedFixedResult = [
    transformedFixedTarget.offsetParent === container,
    transformedFixedTarget.offsetLeft,
    transformedFixedTarget.offsetTop
  ];

  container.innerHTML = '';
  const previousBlock = document.createElement('div');
  previousBlock.style.height = '12px';
  const nestedHost = document.createElement('div');
  nestedHost.innerHTML = '<div id="target" style="border: solid 1px blue;">hi</div>';
  container.append(previousBlock, nestedHost);
  const nestedShadow = nestedHost.attachShadow({ mode: 'open' });
  nestedShadow.innerHTML =
    '<section style="position: relative; margin-left: 20px; margin-top: 100px;">' +
      '<div style="position: absolute; top: 10px; left: 10px;"><slot></slot></div>' +
    '</section>';
  const nestedTarget = nestedHost.querySelector('#target');
  yield; // Publish this scene before reading its geometry.
const nestedResult = [
    nestedTarget.offsetParent === container,
    nestedTarget.offsetLeft,
    nestedTarget.offsetTop
  ];

  container.innerHTML = '';
  const unassignedHost = document.createElement('section');
  unassignedHost.innerHTML = '<div id="target"></div>';
  container.appendChild(unassignedHost);
  unassignedHost.attachShadow({ mode: 'open' }).innerHTML =
    '<section style="position: absolute; top: 50px; left: 50px;">content</section>';
  const unassignedTarget = unassignedHost.querySelector('#target');
  yield; // Publish this scene before reading its geometry.
const unassignedResult = [
    unassignedTarget.offsetParent === null,
    unassignedTarget.offsetLeft,
    unassignedTarget.offsetTop
  ];

  return [
    ...internalResult,
    ...slottedResult,
    ...fixedResult,
    ...transformedFixedResult,
    ...nestedResult,
    ...unassignedResult
  ].join('|');
})()
"#,
        )
        .expect("shadow-scoped offset geometry should evaluate");

    assert_eq!(
        result,
        "true|100|70|true|85|45|true|93|93|53|53|true|85|45|true|30|122|true|0|0"
    );
}

#[test]
fn shadow_host_unassigned_children_are_empty_and_slotted_text_has_layout() {
    let mut vm = new_storage_test_vm("https://shadow-unassigned-geometry.test/");

    let result = eval_with_layout_publications(
        &mut vm,
        r#"
(function* () {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }

  const previous = document.createElement('div');
  const host = document.createElement('div');
  const hidden = document.createElement('span');
  hidden.textContent = 'hidden';
  host.appendChild(hidden);
  document.body.append(previous, host);
  host.attachShadow({mode: 'open'}).innerHTML = '<span>shadow content</span>';

  const slottedHost = document.createElement('div');
  const slotted = document.createElement('span');
  slotted.textContent = 'slotted';
  slottedHost.appendChild(slotted);
  document.body.appendChild(slottedHost);
  slottedHost.attachShadow({mode: 'open'}).innerHTML = '<slot></slot>';
yield; // Publish this scene before reading its geometry.
  const hiddenRect = hidden.getBoundingClientRect();
  const slottedRect = slotted.getBoundingClientRect();

  return JSON.stringify({
    hiddenOffsetTop: hidden.offsetTop,
    hiddenWidth: hiddenRect.width,
    hiddenHeight: hiddenRect.height,
    slottedWidth: slottedRect.width,
    slottedHeight: slottedRect.height
  });
})()
"#,
    )
    .expect("shadow unassigned light geometry should evaluate");

    let result: serde_json::Value =
        serde_json::from_str(&result).expect("shadow geometry should be JSON");
    assert_eq!(result["hiddenOffsetTop"], 0);
    assert_eq!(result["hiddenWidth"], 0.0);
    assert_eq!(result["hiddenHeight"], 0.0);
    assert!(
        result["slottedWidth"]
            .as_f64()
            .is_some_and(|width| width > 0.0)
    );
    assert!(
        result["slottedHeight"]
            .as_f64()
            .is_some_and(|height| height > 0.0)
    );
}

#[test]
fn shadow_flat_tree_offsets_match_chromium_layout_order() {
    let mut vm = new_storage_test_vm("https://shadow-offset-wpt.test/");

    let result = eval_with_layout_publications(
        &mut vm,
        r#"
(function* () {
if (!document.documentElement) {
  document.appendChild(document.createElement('html'));
}
if (!document.body) {
  document.documentElement.appendChild(document.createElement('body'));
}
const body = document.body;
body.setHTMLUnsafe(`
<style>
.box {
  width: 10px;
  height: 10px;
}
</style>

<div>
  <template shadowrootmode=open>
    <style>
    .box {
      width: 10px;
      height: 10px;
    }
    </style>
    <div class=box></div>
    <div style="position: relative">
      <div class=box></div>
      <slot></slot>
    </div>
  </template>
  <div class=box></div>
  <div id=target1 style="position: absolute" class=box></div>
</div>

<span>
  <template shadowrootmode=open>
    <style>
    .box {
      width: 10px;
      height: 10px;
    }
    </style>
    <span class=box></span>
    <span style="position: relative">
      <span class=box></span>
      <slot></slot>
    </span>
  </template>
  <span class=box></span>
  <span id=target2 style="position: absolute" class=box></span>
</span>

<div>
  <template shadowrootmode=open>
    <style>
    .box {
      width: 10px;
      height: 10px;
    }
    </style>
    <div class=box></div>
    <div style="position: relative">
      <div class=box></div>
      <div>
        <template shadowrootmode=open>
          <style>
          .box {
            width: 10px;
            height: 10px;
          }
          </style>
          <div class=box></div>
          <div style="position: relative">
            <div class=box></div>
            <slot></slot>
          </div>
        </template>
        <slot></slot>
      </div>
    </div>
  </template>
  <div class=box></div>
  <div id=target3 style="position: absolute" class=box></div>
</div>
`);
yield; // Publish this scene before reading its geometry.
return [
  target1.offsetTop,
  target2.offsetLeft,
  target3.offsetTop
].join('|');
})()
"#,
    )
    .expect("headless mock shadow boundary offsets should evaluate");

    assert_eq!(result, "38|8|88");
}

#[test]
fn geometry_getters_reuse_latest_layout_across_nodes_and_mutation() {
    let mut vm = new_storage_test_vm("https://oneshot-layout-demand.test/");
    let passes_before = vm
        ._context_host
        .borrow()
        .layout_pass_observability_for_test()
        .1;
    let cache_before = vm.layout_snapshot_cache_observability_for_test();

    let result = eval_with_layout_publications(
        &mut vm,
        r#"
(function* () {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const targets = [];
  for (let index = 0; index < 4; index++) {
    const target = document.createElement('div');
    target.style.height = '10px';
    document.body.appendChild(target);
    targets.push(target);
  }

yield; // Publish this scene before reading its geometry.
  const initialLast = targets[3].offsetTop;
  const first = targets.map(target => target.offsetTop);
  const second = targets.map(target => target.offsetTop);

  const inserted = document.createElement('div');
  inserted.style.height = '5px';
  document.body.insertBefore(inserted, targets[0]);
  const afterInsertion = targets[3].offsetTop;
  return [
    initialLast,
    first[0],
    first[3],
    second[0],
    second[3],
    afterInsertion,
    inserted.offsetTop
  ].join('|');
})()
"#,
    )
    .expect("latest layout snapshot reads should evaluate");

    assert_eq!(result, "38|8|38|8|38|38|0");
    let passes = vm
        ._context_host
        .borrow()
        .layout_pass_observability_for_test()
        .1
        .saturating_sub(passes_before);
    assert_eq!(
        passes, 1,
        "only the explicit fixture publication builds layout"
    );
    let cache_after = vm.layout_snapshot_cache_observability_for_test();
    assert_eq!(cache_after.0, cache_before.0 + 11);
    assert_eq!(cache_after.1, cache_before.1);
    assert_eq!(cache_after.2, cache_before.2 + 1);
    assert!(cache_after.3.is_some());
}

#[test]
fn switching_to_mock_geometry_drops_the_latest_real_layout_snapshot() {
    let mut vm = new_storage_test_vm("https://layout-policy-cache.test/");
    vm.eval(
        "document.appendChild(document.createElement('html')).appendChild(document.createElement('body')); 'installed'",
    )
    .expect("the geometry fixture should initialize");
    vm.publish_layout_for_test()
        .expect("publish the real geometry fixture");
    assert!(
        vm.layout_snapshot_cache_observability_for_test()
            .3
            .is_some()
    );

    vm.set_layout_policy(moli_page_types::LayoutPolicy::Mock);
    assert!(
        vm.layout_snapshot_cache_observability_for_test()
            .3
            .is_none(),
        "Mock policy must not retain a real frozen layout tree"
    );
    let passes_before_mock = vm.layout_pass_observability_for_test().1;
    vm.eval("document.body.offsetTop")
        .expect("mock geometry should remain available");
    assert_eq!(
        vm.layout_pass_observability_for_test().1,
        passes_before_mock
    );
    assert!(
        vm.layout_snapshot_cache_observability_for_test()
            .3
            .is_none()
    );
}

#[test]
fn block_flow_geometry_includes_body_margin_for_following_nodes() {
    let mut vm = new_storage_test_vm("https://mock-flow-height-hint.test/");

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const spacer = document.createElement('div');
  spacer.style.height = '3000px';
  const target = document.createElement('div');
  target.id = 'target';
  spacer.id = 'spacer';
  document.body.append(spacer, target);
  return 'installed';
})()
"#,
    )
    .expect("block-flow geometry fixture should initialize");
    refresh_layout_for_test(&mut vm);
    let initial = vm
        .eval("document.getElementById('target').offsetTop")
        .expect("initial block-flow geometry should evaluate");
    vm.eval("document.getElementById('spacer').style.height = '48px'; 'mutated'")
        .expect("block-flow height mutation should evaluate");
    refresh_layout_for_test(&mut vm);
    let mutated = vm
        .eval("document.getElementById('target').offsetTop")
        .expect("refreshed block-flow geometry should evaluate");

    assert_eq!(format!("{initial}|{mutated}"), "3008|56");
}

#[test]
fn body_default_geometry_tracks_each_css_margin_axis() {
    let mut vm = new_parsed_test_vm(
        "https://body-axis-margin-geometry.test/",
        r#"<html><head></head><body></body></html>"#,
    );

    vm.eval(
        r#"
(() => {
  const style = document.createElement('style');
  document.head.appendChild(style);
  const target = document.createElement('div');
  target.id = 'target';
  target.style.cssText = 'width: 10px; height: 10px;';
  document.body.appendChild(target);
  return 'installed';
})()
"#,
    )
    .expect("body margin geometry fixture should initialize");

    let mut rects = Vec::new();
    for css in [
        "",
        "body { margin-left: 0; }",
        "body { margin-top: 0; }",
        "body { margin: 0; }",
    ] {
        vm.eval(&format!(
            "document.querySelector('style').textContent = {}; 'styled'",
            serde_json::to_string(css).expect("CSS fixture should serialize")
        ))
        .expect("body margin mutation should evaluate");
        refresh_layout_for_test(&mut vm);
        rects.push(
            vm.eval(
                "(() => { const rect = document.getElementById('target').getBoundingClientRect(); return `${rect.x},${rect.y}`; })()",
            )
            .expect("refreshed body margin geometry should evaluate"),
        );
    }

    assert_eq!(rects.join("|"), "8,8|0,8|8,0|0,0");
}
#[test]
fn child_content_document_created_elements_expose_geometry_methods() {
    let mut vm = new_storage_test_vm("https://child-created-geometry.test/");

    let result = eval_with_layout_publications(
        &mut vm,
        r#"
(function* () {
  const frame = document.createElement('iframe');
  (document.body || document.documentElement || document).appendChild(frame);
  const doc = frame.contentDocument;
  doc.head.appendChild(doc.createElement('style')).textContent = 'body { margin-left: 0; }';
  const item = doc.createElement('div');
  item.id = 'item';
  doc.body.append(item);
  yield; // Publish this scene before reading its geometry.
const rect = item.getBoundingClientRect();
  return [
    typeof item.getBoundingClientRect,
    typeof item.getClientRects,
    rect.x,
    rect.width > 0
  ].join('|');
})()
"#,
    )
    .expect("child document created geometry should evaluate");

    assert_eq!(result, "function|function|0|true");
}
#[test]
fn geometry_rect_objects_and_lists_expose_their_webidl_shapes() {
    let mut vm = new_rendered_test_vm(
        "https://geometry-domrect-shape.test/",
        "<!doctype html><body><div id='node'>text</div></body>",
    );

    let result = vm
        .eval(
            r#"
(() => {
  const node = document.getElementById('node');
  const rect = node.getBoundingClientRect();
  const rects = node.getClientRects();
  const range = document.createRange();
  range.selectNodeContents(node);
  const rangeRect = range.getBoundingClientRect();
  const rangeRects = range.getClientRects();
  const observer = new ResizeObserver(() => {});
  observer.observe(node);
  const entries = observer.takeRecords();
  const contentRect = entries[0].contentRect;
  const json = rect.toJSON();
  return [
    rect instanceof DOMRect,
    rect instanceof DOMRectReadOnly,
    Object.keys(rect).join(','),
    typeof rect.toJSON,
    Object.keys(json).join(','),
    [
      'x', 'y', 'width', 'height', 'top', 'right', 'bottom', 'left'
    ].every(name => json[name] === rect[name]),
    rects instanceof DOMRectList,
    Array.isArray(rects),
    Object.prototype.toString.call(rects),
    rects.length,
    rects[0] instanceof DOMRect,
    rects.item(0) === rects[0],
    typeof rects[0].toJSON,
    rangeRect instanceof DOMRect,
    typeof rangeRect.toJSON,
    rangeRects instanceof DOMRectList,
    rangeRects[0] instanceof DOMRect,
    Object.getPrototypeOf(contentRect) === DOMRectReadOnly.prototype,
    typeof contentRect.toJSON,
    Object.hasOwn(DOMRectReadOnly.prototype, 'toJSON'),
    Object.hasOwn(DOMRect.prototype, 'toJSON')
  ].join('|');
})()
"#,
        )
        .expect("geometry rect objects should expose DOMRect-compatible shapes");

    assert_eq!(
        result,
        concat!(
            "true|true||function|x,y,width,height,top,right,bottom,left|true|",
            "true|false|[object DOMRectList]|1|true|true|function|true|function|",
            "true|true|true|function|true|false"
        )
    );
}

#[test]
fn dom_rect_list_item_checks_bounds_before_reading_inherited_array_properties() {
    let mut vm = new_rendered_test_vm(
        "https://domrect-list-item-bounds.test/",
        "<!doctype html><body><div id='node'>text</div><div id='hidden' style='display:none'>hidden</div></body>",
    );

    // Calibrated against /usr/bin/chromium 145.0.7632.116.
    let result = vm
        .eval(
            r#"
(() => {
  const node = document.getElementById('node');
  const range = document.createRange();
  range.selectNodeContents(node);
  const emptyRange = document.createRange();
  const lists = [node.getClientRects(), range.getClientRects(),
    document.getElementById('hidden').getClientRects(), emptyRange.getClientRects()];
  const probe = list => [list.length > 0,
    list.item(0) === (list.length === 0 ? null : list[0]),
    list.item(list.length) === null,
    list.item(20) === null,
    list.item(-1) === null];
  const baseline = lists.map(probe);
  const indices = [0, 1, 20, 4294967295];
  const saved = indices.map(index => Object.getOwnPropertyDescriptor(Array.prototype, index));
  let inheritedValues;
  try {
    for (const index of indices) {
      Object.defineProperty(Array.prototype, index, {
        value: 'inherited rectangle', writable: true, configurable: true
      });
    }
    inheritedValues = lists.map(probe);
  } finally {
    indices.forEach((index, i) => {
      if (saved[i]) Object.defineProperty(Array.prototype, index, saved[i]);
      else delete Array.prototype[index];
    });
  }
  let getterReads = 0;
  let inheritedGetter;
  try {
    Object.defineProperty(Array.prototype, '20', {configurable: true,
      get() { getterReads++; return 'inherited getter rectangle'; }});
    inheritedGetter = lists.map(list => list.item(20) === null);
  } finally {
    if (saved[2]) Object.defineProperty(Array.prototype, '20', saved[2]);
    else delete Array.prototype[20];
  }
  let conversions = 0;
  const convertedIndices = lists.map(list =>
    list.item({valueOf() { conversions++; return 20; }}) === null);
  return JSON.stringify({baseline, inheritedValues, inheritedGetter, getterReads,
    convertedIndices, conversions});
})()
"#,
        )
        .expect("DOMRectList.item should check bounds before reading the backing array");

    let result: serde_json::Value =
        serde_json::from_str(&result).expect("DOMRectList.item bounds probe should return JSON");
    let expected_rows = serde_json::json!([
        [true, true, true, true, true],
        [true, true, true, true, true],
        [false, true, true, true, true],
        [false, true, true, true, true],
    ]);
    assert_eq!(
        result,
        serde_json::json!({
            "baseline": expected_rows,
            "inheritedValues": expected_rows,
            "inheritedGetter": [true, true, true, true],
            "getterReads": 0,
            "convertedIndices": [true, true, true, true],
            "conversions": 4,
        })
    );
}

#[test]
fn dom_rect_lists_support_iteration_for_element_and_range_geometry() {
    let mut vm = new_rendered_test_vm(
        "https://domrect-list-iteration.test/",
        "<!doctype html><body><div id='node'>text</div><div id='hidden' style='display:none'>hidden</div></body>",
    );

    // Calibrated against /usr/bin/chromium 145.0.7632.116.
    let result = vm
        .eval(
            r#"
(() => {
  const node = document.getElementById('node');
  const range = document.createRange();
  range.selectNodeContents(node);
  const emptyRange = document.createRange();
  const lists = [node.getClientRects(), range.getClientRects(),
    document.getElementById('hidden').getClientRects(), emptyRange.getClientRects()];
  const descriptor = Object.getOwnPropertyDescriptor(DOMRectList.prototype, Symbol.iterator);
  return JSON.stringify({
    prototype: [typeof descriptor.value, descriptor.value === Array.prototype.values,
      descriptor.writable, descriptor.enumerable, descriptor.configurable],
    iteration: lists.map(list => {
      const spread = [...list];
      const iterated = [];
      for (const rect of list) iterated.push(rect);
      return [list.length > 0,
        spread.length === list.length && spread.every((rect, index) => rect === list[index]),
        iterated.length === list.length && iterated.every((rect, index) => rect === list[index])];
    }),
    generic: [...descriptor.value.call({0: 'first', 1: 'second', length: 2})],
  });
})()
"#,
        )
        .expect("Element and Range DOMRectLists should be iterable");

    assert_eq!(
        result,
        r#"{"prototype":["function",true,true,false,true],"iteration":[[true,true,true],[true,true,true],[false,true,true],[false,true,true]],"generic":["first","second"]}"#
    );
}

#[test]
fn dom_rect_readonly_is_constructible_and_to_json_uses_the_function_realm() {
    let mut vm = new_storage_test_vm("https://domrect-readonly-constructor.test/");

    vm.eval(
        r#"
(() => {
  const root = document.documentElement ||
    document.appendChild(document.createElement("html"));
  const body = document.body || root.appendChild(document.createElement("body"));
  const frame = document.createElement("iframe");
  frame.id = "domrect-readonly-realm";
  body.appendChild(frame);
})()
"#,
    )
    .expect("DOMRectReadOnly child frame should be created");
    materialize_single_child_default_realm_for_test(&mut vm, "DOMRectReadOnly toJSON child Realm");

    let result = vm
        .eval(
            r#"
(() => {
  const other = document.getElementById("domrect-readonly-realm").contentWindow;
  const rect = new DOMRectReadOnly(1, 2, 3, 4);
  const json = other.DOMRectReadOnly.prototype.toJSON.call(rect);
  let callError;
  try {
    other.DOMRectReadOnly();
  } catch (error) {
    callError = [error.name, error instanceof other.TypeError].join(":");
  }
  return [
    rect instanceof DOMRectReadOnly,
    rect instanceof DOMRect,
    [rect.x, rect.y, rect.width, rect.height, rect.top, rect.right,
      rect.bottom, rect.left].join(","),
    Object.getPrototypeOf(json) === other.Object.prototype,
    Object.getPrototypeOf(json) === Object.prototype,
    JSON.stringify(json),
    callError
  ].join("|");
})()
"#,
        )
        .expect("DOMRectReadOnly constructor and cross-Realm toJSON should evaluate");

    assert_eq!(
        result,
        "true|false|1,2,3,4,2,4,6,1|true|false|{\"x\":1,\"y\":2,\"width\":3,\"height\":4,\"top\":2,\"right\":4,\"bottom\":6,\"left\":1}|TypeError:true"
    );
}

#[test]
fn dom_rect_from_rect_factories_create_their_declared_interface_in_the_function_realm() {
    let mut vm = new_storage_test_vm("https://domrect-from-rect.test/");

    vm.eval(
        r#"
(() => {
  const root = document.documentElement ||
    document.appendChild(document.createElement("html"));
  const body = document.body || root.appendChild(document.createElement("body"));
  const frame = document.createElement("iframe");
  frame.id = "domrect-from-rect-realm";
  body.appendChild(frame);
})()
"#,
    )
    .expect("DOMRect factory child frame should be created");
    materialize_single_child_default_realm_for_test(&mut vm, "DOMRect factory child Realm");

    let result = vm
        .eval(
            r#"
(() => {
  const other = document.getElementById("domrect-from-rect-realm").contentWindow;
  const mutable = other.DOMRect.fromRect({x: "1", y: 2, width: 3, height: 4});
  const readonly = other.DOMRectReadOnly.fromRect(mutable);
  const empty = other.DOMRectReadOnly.fromRect(null);
  return [
    other.DOMRect.fromRect.length,
    other.DOMRectReadOnly.fromRect.length,
    mutable instanceof other.DOMRect,
    mutable instanceof DOMRect,
    readonly instanceof other.DOMRectReadOnly,
    readonly instanceof other.DOMRect,
    readonly instanceof DOMRectReadOnly,
    [readonly.x, readonly.y, readonly.width, readonly.height].join(","),
    [empty.x, empty.y, empty.width, empty.height].join(",")
  ].join("|");
})()
"#,
        )
        .expect("DOMRect factories should evaluate");

    assert_eq!(result, "0|0|true|false|true|false|false|1,2,3,4|0,0,0,0");
}

#[test]
fn fragment_anchor_scroll_ignores_shadow_tree_targets() {
    let mut vm = new_storage_test_vm("https://fragment-shadow-scroll.test/");

    let result = eval_with_layout_publications(
        &mut vm,
        r##"
(function* () {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const container = document.createElement('div');
  document.body.appendChild(container);
  function tall(id) {
    return '<div style="height: 2000px"><a href="#' + id + '">Go</a></div>';
  }

  container.innerHTML = tall('doc-target') + '<div id="doc-target">target</div>';
  yield; // Publish this scene before reading its geometry.
container.querySelector('a').click();
  const documentTargetScrolls = window.pageYOffset > 0;

  window.scrollTo(0, 0);
  container.innerHTML = tall('shadow-target') + '<div id="host"></div>';
  container.querySelector('#host').attachShadow({ mode: 'open' }).innerHTML =
    '<div id="shadow-target">shadow</div>';
  yield;
  container.querySelector('a').click();
  const shadowTargetIgnored = window.pageYOffset === 0;

  window.scrollTo(0, 0);
  container.innerHTML =
    tall('duplicate-target') +
    '<div id="host"></div>' +
    tall('duplicate-target') +
    '<a name="duplicate-target">document target</a>';
  const host = container.querySelector('#host');
  host.attachShadow({ mode: 'open' }).innerHTML =
    '<div id="duplicate-target">shadow</div>';
  yield;
  container.querySelector('a').click();
  const duplicateUsesDocumentTree = window.pageYOffset > host.offsetTop;

  return [documentTargetScrolls, shadowTargetIgnored, duplicateUsesDocumentTree].join('|');
})()
"##,
    )
    .expect("fragment anchor scroll should evaluate");

    assert_eq!(result, "true|true|true");
}
