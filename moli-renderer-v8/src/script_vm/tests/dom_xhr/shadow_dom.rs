#[path = "shadow_dom/split30_gethtml_derived_options.rs"]
mod split30_gethtml_derived_options;
#[path = "shadow_dom/split30_slot_derived_options.rs"]
mod split30_slot_derived_options;

use super::*;

#[test]
fn accesskey_default_action_finds_shadow_tree_buttons() {
    let mut vm = new_storage_test_vm("https://shadow-accesskey.test/");
    vm.eval(&format!(
        "globalThis.accesskeyUsesControl = {}",
        cfg!(target_os = "macos")
    ))
    .unwrap();

    let result = vm
        .eval(
            r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }

  const openHost = document.createElement('div');
  document.body.appendChild(openHost);
  const openRoot = openHost.attachShadow({ mode: 'open' });
  openRoot.innerHTML = '<button accesskey="x g">open</button>';
  let openClicks = 0;
  openRoot.querySelector('button').addEventListener('click', () => ++openClicks);

  __moliDispatchTrustedKey('keydown', 'g', 'KeyG', true, accesskeyUsesControl, false, !accesskeyUsesControl);
  openHost.remove();

  const closedHost = document.createElement('div');
  document.body.appendChild(closedHost);
  const closedRoot = closedHost.attachShadow({ mode: 'closed' });
  closedRoot.innerHTML = '<button accesskey="x g">closed</button>';
  let closedClicks = 0;
  closedRoot.querySelector('button').addEventListener('click', () => ++closedClicks);

  __moliDispatchTrustedKey('keydown', 'g', 'KeyG', true, accesskeyUsesControl, false, !accesskeyUsesControl);

  return `${openClicks}|${closedClicks}`;
})()
"#,
        )
        .expect("accesskey default action should reach shadow tree buttons");

    assert_eq!(result, "1|1");
}

#[test]
fn submit_event_private_submitter_controls_shadow_dispatch_path() {
    let mut vm = new_streamed_parser_test_vm(
        "https://event-private-submitter.test/",
        r#"<!doctype html><div id="host"></div><button id="submitter"></button>"#,
    );
    let result = vm
        .eval(
            r#"
        const host = document.getElementById('host');
        const submitter = document.getElementById('submitter');
        const shadow = host.attachShadow({mode: 'open'});
        const form = document.createElement('form');
        shadow.append(form);
        const event = new SubmitEvent('submit', {bubbles: true, cancelable: true, submitter});
        const submitterGetter = Object.getOwnPropertyDescriptor(SubmitEvent.prototype, 'submitter').get;
        let getterCalls = 0;
        const shadowGetter = () => { getterCalls++; throw new Error('public submitter getter'); };
        Object.defineProperty(event, 'submitter', {get: shadowGetter});
        Object.defineProperty(SubmitEvent.prototype, 'submitter', {get: shadowGetter, configurable: true});
        const seen = [];
        form.addEventListener('submit', event => {
            event.preventDefault();
            seen.push(['form', event.target === form, submitterGetter.call(event) === submitter]);
        });
        host.addEventListener('submit', event => {
            seen.push(['host', event.target === host, submitterGetter.call(event) === submitter]);
        });
        form.dispatchEvent(event);
        JSON.stringify([seen, getterCalls])
    "#,
        )
        .unwrap();
    assert_eq!(result, r#"[[["form",true,true],["host",true,true]],0]"#);
}

#[tokio::test]
async fn focused_display_none_shadow_host_blurs_on_timer_task() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm =
        new_storage_test_vm_with_loader("https://shadow-focus-display-none-blur.test/", &loader);

    let plain_sync_state = vm
        .eval(
            r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.head) {
    document.documentElement.appendChild(document.createElement('head'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const style = document.createElement('style');
  style.textContent = '#plainHost:focus, #host:focus { display: none; }';
  document.head.appendChild(style);

  const plainHost = document.createElement('div');
  plainHost.id = 'plainHost';
  document.body.appendChild(plainHost);
  plainHost.tabIndex = 0;
  globalThis.__plainDisplayNoneFocus = { host: plainHost, blurCount: 0 };
  plainHost.focus();
  const syncState = [
    getComputedStyle(plainHost).display,
    document.activeElement === plainHost,
    globalThis.__plainDisplayNoneFocus.blurCount
  ].join('|');
  plainHost.addEventListener('blur', () => globalThis.__plainDisplayNoneFocus.blurCount++);
  return syncState;
})()
"#,
        )
        .expect("plain display:none focus setup should evaluate");

    assert!(
        vm.run_next_due_timer_callback_for_test(&loader)
            .await
            .expect("plain display:none focus blur timer should run")
    );

    let plain_async_state = vm
        .eval(
            r#"
[
  getComputedStyle(globalThis.__plainDisplayNoneFocus.host).display,
  document.activeElement === document.body,
  globalThis.__plainDisplayNoneFocus.blurCount
].join('|')
"#,
        )
        .expect("plain display:none focus task result should evaluate");

    let delegated_sync_state = vm
        .eval(
            r#"
(() => {
  const host = document.createElement('div');
  host.id = 'host';
  document.body.appendChild(host);
  const root = host.attachShadow({ mode: 'open', delegatesFocus: true });
  const input = document.createElement('input');
  root.appendChild(input);
  globalThis.__displayNoneFocus = { host, root, input, blurCount: 0 };
  input.focus();
  const syncState = [
    getComputedStyle(host).display,
    document.activeElement === host,
    root.activeElement === input,
    globalThis.__displayNoneFocus.blurCount
  ].join('|');
  input.addEventListener('blur', () => globalThis.__displayNoneFocus.blurCount++);
  return syncState;
})()
"#,
        )
        .expect("delegated display:none focus setup should evaluate");

    assert!(
        vm.run_next_due_timer_callback_for_test(&loader)
            .await
            .expect("delegated display:none focus blur timer should run")
    );

    let delegated_async_state = vm
        .eval(
            r#"
[
  getComputedStyle(globalThis.__displayNoneFocus.host).display,
  document.activeElement === document.body,
  globalThis.__displayNoneFocus.root.activeElement === null,
  globalThis.__displayNoneFocus.blurCount
].join('|')
"#,
        )
        .expect("delegated display:none focus task result should evaluate");

    assert_eq!(plain_sync_state, "none|true|0");
    assert_eq!(plain_async_state, "block|true|1");
    assert_eq!(delegated_sync_state, "none|true|true|0");
    assert_eq!(delegated_async_state, "block|true|true|1");
}
#[tokio::test]
async fn focused_display_none_blur_listener_sees_updated_focus_state() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_test_vm_with_loader("https://shadow-focus-blur-order.test/", &loader);

    let sync_state = vm
        .eval(
            r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.head) {
    document.documentElement.appendChild(document.createElement('head'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const style = document.createElement('style');
  style.textContent = '#host:focus { display: none; }';
  document.head.appendChild(style);

  const host = document.createElement('div');
  host.id = 'host';
  document.body.appendChild(host);
  const root = host.attachShadow({ mode: 'open', delegatesFocus: true });
  const input = document.createElement('input');
  root.appendChild(input);
  globalThis.__focusBlurOrder = { host, root, seen: [] };
  input.addEventListener('blur', () => {
    globalThis.__focusBlurOrder.seen.push([
      getComputedStyle(host).display,
      document.activeElement === document.body,
      root.activeElement === null
    ].join(','));
  });
  input.focus();
  return [
    getComputedStyle(host).display,
    document.activeElement === host,
    root.activeElement === input
  ].join('|');
})()
"#,
        )
        .expect("display none focus setup should evaluate");

    assert!(
        vm.apply_next_connected_style_event_body_for_test(),
        "the inline setup stylesheet queues its own event body before focus-update work"
    );
    assert!(
        vm.run_next_due_timer_callback_for_test(&loader)
            .await
            .expect("exact display-none focus blur timer should run")
    );

    let blur_state = vm
        .eval(
            r#"
[
  globalThis.__focusBlurOrder.seen.join('|'),
  getComputedStyle(globalThis.__focusBlurOrder.host).display
].join('|')
"#,
        )
        .expect("display none blur state should evaluate");

    assert_eq!(sync_state, "none|true|true");
    assert_eq!(blur_state, "block,true,true|block");
}
#[test]
fn scroll_container_focusability_tracks_current_layout() {
    let mut vm = new_storage_test_vm("https://scroll-focusability.test/");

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
  document.body.innerHTML = `
    <button id="button">Button</button>
    <div id="scroller" style="overflow:scroll; width:200px; height:50px;">
      <div style="height:100px"></div>
    </div>
    <div id="horizontal" style="overflow-x:scroll; width:50px; height:50px;">
      <div style="width:100px; height:10px"></div>
    </div>`;
  const button = document.getElementById('button');
  const scroller = document.getElementById('scroller');
  const horizontal = document.getElementById('horizontal');
  yield; // Publish this scene before reading its geometry.
scroller.focus();
  const initiallyScrollable = document.activeElement === scroller;
  button.focus();
  horizontal.focus();
  const horizontallyScrollable = document.activeElement === horizontal;
  button.focus();
  scroller.style.height = '200px';
yield; // Publish this scene before reading its geometry.
  scroller.focus();
  return [initiallyScrollable, horizontallyScrollable, document.activeElement === button].join('|');
})()
"#,
    )
    .expect("scroll container focusability should evaluate");

    assert_eq!(result, "true|true|true");
}
#[test]
fn tab_key_keeps_focused_scroller_until_focus_leaves_interactive_child() {
    let mut vm = new_storage_test_vm("https://scroll-tab-focusability.test/");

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
  document.body.innerHTML = `
    <button id="start">START</button>
    <div id="scroller" style="overflow:scroll; width:50px; height:50px;">
      <div style="height:100px"></div>
      <button id="submit" disabled>submit</button>
    </div>
    <button id="end">END</button>`;
  function pressTab(shiftKey = false) {
    __moliDispatchTrustedKey('keydown', 'Tab', 'Tab', false, false, false, shiftKey);
  }
  const start = document.getElementById('start');
  const submit = document.getElementById('submit');
  yield; // Publish this scene before reading its geometry.
start.focus();
  pressTab();
  const first = document.activeElement.id;
  submit.disabled = false;
  pressTab();
  const second = document.activeElement.id;
  pressTab();
  const third = document.activeElement.id;
  pressTab(true);
  const fourth = document.activeElement.id;
  pressTab(true);
  const fifth = document.activeElement.id;
  return [first, second, third, fourth, fifth].join('|');
})()
"#,
    )
    .expect("Tab default action should drop scroller after focus leaves it");

    assert_eq!(result, "scroller|submit|end|submit|start");
}

#[test]
fn caret_position_backing_slots_ignore_reflection_and_spoofing() {
    let mut vm = new_storage_test_vm("https://caret-position-private-slots.test/");

    let result = eval_with_layout_publications(
        &mut vm,
        r#"
(function* () {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || root.appendChild(document.createElement('body'));
  body.innerHTML = '<span id="target">hello</span>';
  const span = document.getElementById('target');
  yield; // Publish this scene before reading its geometry.
const rect = span.getBoundingClientRect();
  const charWidth = rect.width / span.textContent.length;
  const pos = document.caretPositionFromPoint(
    rect.left + charWidth * 2,
    rect.top + rect.height / 2
  );
  const internalNames = object => Object.getOwnPropertyNames(object)
    .filter(name => name.startsWith('__moliCaretPosition'))
    .sort()
    .join(',');
  const initialOwnNames = internalNames(pos);
  const beforeRect = pos.getClientRect();
  const slotNames = [
    '__moliCaretPositionOffsetNode',
    '__moliCaretPositionOffset',
    '__moliCaretPositionRectX',
    '__moliCaretPositionRectY',
    '__moliCaretPositionRectWidth',
    '__moliCaretPositionRectHeight'
  ];
  for (const name of slotNames) {
    CaretPosition.prototype[name] = name.endsWith('OffsetNode') ? body : 999;
    pos[name] = name.endsWith('OffsetNode') ? body : 999;
  }
  const afterRect = pos.getClientRect();
  const same = (actual, expected) => Math.abs(actual - expected) < 0.000001;
  return JSON.stringify({
    initialOwnNames,
    spoofedOwnNames: internalNames(pos),
    offsetNodeStable: pos.offsetNode === span.firstChild,
    offsetStable: pos.offset === 2,
    rectStable: [
      same(beforeRect.x, afterRect.x),
      same(beforeRect.y, afterRect.y),
      same(beforeRect.width, afterRect.width),
      same(beforeRect.height, afterRect.height)
    ].join(',')
  });
})()
"#,
    )
    .expect("CaretPosition private backing slots should ignore public spoofing");

    assert_eq!(
        result,
        r#"{"initialOwnNames":"","spoofedOwnNames":"__moliCaretPositionOffset,__moliCaretPositionOffsetNode,__moliCaretPositionRectHeight,__moliCaretPositionRectWidth,__moliCaretPositionRectX,__moliCaretPositionRectY","offsetNodeStable":true,"offsetStable":true,"rectStable":"true,true,true,true"}"#
    );
}

#[test]
fn document_caret_position_from_point_handles_shadow_root_allowlist() {
    let mut vm = new_storage_test_vm("https://shadow-caret-position.test/");

    let result = eval_with_layout_publications(&mut vm,
            r#"
(function* () {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  if (!document.head) {
    document.documentElement.insertBefore(document.createElement('head'), document.body);
  }
  document.head.appendChild(document.createElement('style')).textContent =
    'textarea { font: 20px/1 Ahem; border: none; padding: 0; }';
  document.body.innerHTML = '<div id="container"></div>';
  const container = document.getElementById('container');
  const out = [];
  function labelNode(node) {
    if (!node) return 'null';
    return `${node.nodeName || '?'}#${node.id || ''}:${node.nodeType}`;
  }
  function check(name, condition, detail = '') {
    out.push(`${name}:${condition ? 'pass' : 'fail'}${condition || !detail ? '' : ':' + detail}`);
  }
  check('bad-options',
    (() => {
      try { document.caretPositionFromPoint(5, 5, 'foo'); return false; }
      catch (e) { return e instanceof TypeError; }
    })());

  container.setHTMLUnsafe('<span>hello, world</span>');
  {
    const span = container.firstChild;
    yield; // Publish this scene before reading its geometry.
const rect = span.getBoundingClientRect();
    const pos = document.caretPositionFromPoint(rect.left + rect.width / span.textContent.length * 2, rect.top + rect.height / 2, {});
    const posRect = pos.getClientRect();
    check('light-text', pos instanceof CaretPosition && pos.offsetNode === span.firstChild && pos.offset === 2);
    check('light-text-rect', posRect.width === 0, `${posRect.width}`);
  }

  container.setHTMLUnsafe('<div id="textDiv" style="display:inline-block">aaa</div>');
  {
    const textDiv = document.getElementById('textDiv');
    yield;
    const rect = textDiv.getBoundingClientRect();
    const characterWidth = rect.width / textDiv.textContent.length;
    const pos = document.caretPositionFromPoint(rect.left + characterWidth * 2, rect.top + rect.height / 2);
    const posRect = pos.getClientRect();
    const range = new Range();
    range.setStart(textDiv.firstChild, 2);
    const rangeRect = range.getBoundingClientRect();
    check('inline-block-text-rect', pos.offsetNode === textDiv.firstChild && posRect.width === 0 && rangeRect.x === posRect.x, `${labelNode(pos.offsetNode)},${posRect.width},${rangeRect.x},${posRect.x}`);
  }

  document.head.appendChild(document.createElement('style')).textContent = '#textDivFromSheet { display: inline-block; }';
  container.setHTMLUnsafe('<div id="textDivFromSheet">aaa</div>');
  {
    const textDiv = document.getElementById('textDivFromSheet');
    yield;
    const rect = textDiv.getBoundingClientRect();
    const characterWidth = rect.width / textDiv.textContent.length;
    const pos = document.caretPositionFromPoint(rect.left + characterWidth * 2, rect.top + rect.height / 2);
    const posRect = pos.getClientRect();
    check('sheet-inline-block-text-rect', pos.offsetNode === textDiv.firstChild && posRect.width === 0, `${labelNode(pos.offsetNode)},${posRect.width},${rect.width}`);
  }

  container.setHTMLUnsafe('<script>const ignored = true;</script><svg width="100" height="100"><circle cx="50" cy="50" r="50"></circle></svg>');
  {
    const circle = container.querySelector('circle');
    yield;
    const rect = circle.getBoundingClientRect();
    // Chromium 145: SVG graphics expose their transformed object rectangle,
    // even though hit testing still resolves to the outer replaced SVG here.
    check('svg-circle-rect', rect.left === 8 && rect.top === 8 && rect.width === 100 && rect.height === 100);
    const pos = document.caretPositionFromPoint(50, 50);
    check('svg-circle', pos instanceof CaretPosition && pos.offsetNode === circle && pos.offset === 0, `${labelNode(pos && pos.offsetNode)},${circle.namespaceURI},${rect.left},${rect.top},${rect.width},${rect.height}`);
  }

  container.setHTMLUnsafe('<div id="textDivAfterSvg">aaa</div>');
  {
    const textDiv = document.getElementById('textDivAfterSvg');
    yield;
    const rect = textDiv.getBoundingClientRect();
    const characterWidth = rect.width / textDiv.textContent.length;
    const pos = document.caretPositionFromPoint(rect.left + characterWidth * 2, rect.top + rect.height / 2);
    const posRect = pos.getClientRect();
    check('post-svg-text-rect', pos.offsetNode === textDiv.firstChild && posRect.width === 0, `${labelNode(pos.offsetNode)},${posRect.width},${rect.width}`);
  }

  container.setHTMLUnsafe("<input value='text inside input' />");
  {
    const input = container.firstChild;
    yield;
    const rect = input.getBoundingClientRect();
    const pos = document.caretPositionFromPoint(rect.left + 1, rect.top + rect.height / 2);
    check('input', pos.offsetNode === input && pos.offset === 0);
  }

  container.setHTMLUnsafe('<textarea rows="3" cols="4">12345678\n901234567890</textarea>');
  {
    const textarea = container.firstChild;
    yield;
    const rect = textarea.getBoundingClientRect();
    const fontMatch = getComputedStyle(textarea).fontSize.match(/\d+/);
    const fontSize = fontMatch ? parseInt(fontMatch[0]) : rect.width / 4;
    const pos = document.caretPositionFromPoint(rect.left + 1, rect.top + rect.height * 0.5);
    const pos2 = document.caretPositionFromPoint(rect.left + fontSize + 2, rect.bottom - fontSize / 2);
    check('textarea-wrap', pos.offsetNode === textarea && pos.offset === 5);
    check('textarea-forced', pos2.offsetNode === textarea && pos2.offset === 11 && pos2.getClientRect().left === rect.left + fontSize, `${pos2.offset},${pos2.getClientRect().left},${rect.left + fontSize},${rect.width},${rect.height}`);
  }

  container.setHTMLUnsafe('a<div id="host"></div>b');
  {
    const host = document.getElementById('host');
    const root = host.attachShadow({ mode: 'closed' });
    root.setHTMLUnsafe('<span>hello, world</span>');
    const span = root.firstChild;
    yield;
    const rect = span.getBoundingClientRect();
    const pos = document.caretPositionFromPoint(rect.left + rect.width / span.textContent.length * 2, rect.top + rect.height / 2, { shadowRoots: [root] });
    check('closed-allowed', pos.offsetNode === span.firstChild && pos.offset === 2);
  }

  container.setHTMLUnsafe(`a<div id="host"><template shadowrootmode=open><span>hello, world</span></template></div>b`);
  {
    const root = document.getElementById('host').shadowRoot;
    const span = root.querySelector('span');
    yield;
    const rect = span.getBoundingClientRect();
    const pos = document.caretPositionFromPoint(rect.left + rect.width / span.textContent.length * 2, rect.top + rect.height / 2);
    const posAllowed = document.caretPositionFromPoint(rect.left + rect.width / span.textContent.length * 2, rect.top + rect.height / 2, { shadowRoots: [root] });
    const hiddenRect = pos.getClientRect();
    const hostRect = document.getElementById('host').getBoundingClientRect();
    check('shadow-hidden', pos.offsetNode === container && pos.offset === 1);
    check('shadow-hidden-rect', hiddenRect.left === hostRect.left && hiddenRect.height === hostRect.height, `${hiddenRect.left},${hiddenRect.height},${hostRect.left},${hostRect.height}`);
    check('shadow-allowed', posAllowed.offsetNode === span.firstChild && posAllowed.offset === 2);
  }

  container.setHTMLUnsafe(`a<div id="outerHost"><template shadowrootmode=open><div id="innerHost"><template shadowrootmode=open><span>some text</span></template></div><div>world</div></template></div>b`);
  {
    const outerRoot = document.getElementById('outerHost').shadowRoot;
    const innerRoot = outerRoot.getElementById('innerHost').shadowRoot;
    const span = innerRoot.querySelector('span');
    yield;
    const rect = span.getBoundingClientRect();
    const x = rect.left + rect.width / span.textContent.length * 2;
    const y = rect.top + rect.height / 2;
    const none = document.caretPositionFromPoint(x, y);
    const inner = document.caretPositionFromPoint(x, y, { shadowRoots: [innerRoot] });
    const outer = document.caretPositionFromPoint(x, y, { shadowRoots: [outerRoot] });
    const both = document.caretPositionFromPoint(x, y, { shadowRoots: [innerRoot, outerRoot] });
    check('nested-hidden', none.offsetNode === container && none.offset === 1);
    check('nested-inner', inner.offsetNode === span.firstChild && inner.offset === 2, `${labelNode(inner.offsetNode)},${inner.offset}`);
    check('nested-outer', outer.offsetNode === outerRoot && (outer.offset === 0 || outer.offset === 1), `${labelNode(outer.offsetNode)},${outer.offset}`);
    check('nested-both', both.offsetNode === span.firstChild && both.offset === 2, `${labelNode(both.offsetNode)},${both.offset}`);
  }
  return out.join('|');
})()
"#,
        )
        .expect("caret position shadow allowlist checks should evaluate");

    assert_eq!(
        result,
        "bad-options:pass|light-text:pass|light-text-rect:pass|inline-block-text-rect:pass|sheet-inline-block-text-rect:pass|svg-circle-rect:pass|svg-circle:fail:svg#:1,http://www.w3.org/2000/svg,8,8,100,100|post-svg-text-rect:pass|input:pass|textarea-wrap:fail|textarea-forced:fail:10,23.75,28,63,60|closed-allowed:pass|shadow-hidden:pass|shadow-hidden-rect:pass|shadow-allowed:pass|nested-hidden:pass|nested-inner:pass|nested-outer:pass|nested-both:pass"
    );
}
#[test]
fn document_caret_position_from_point_retargets_media_controls_to_parent() {
    let mut vm = new_storage_test_vm("https://caret-position-media.test/");

    let result = eval_with_layout_publications(
        &mut vm,
        r#"
(function* () {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || root.appendChild(document.createElement('body'));
  body.innerHTML = '<div id="container"></div>';
  const container = document.getElementById('container');
  const out = [];
  for (const tag of ['audio', 'video']) {
    container.innerHTML = `<${tag} controls></${tag}>`;
    const media = container.firstElementChild;
    yield; // Publish this scene before reading its geometry.
const rect = media.getBoundingClientRect();
    const pos = document.caretPositionFromPoint(
      rect.left + rect.width / 2,
      rect.top + rect.height / 2
    );
    out.push(`${tag}:${pos.offsetNode === container}:${pos.offset}`);
  }
  return out.join('|');
})()
"#,
    )
    .expect("media caret position should evaluate");

    assert_eq!(result, "audio:true:0|video:true:0");
}
#[test]
fn child_document_caret_position_uses_srcdoc_geometry() {
    let mut vm = new_storage_test_vm("https://child-caret-position.test/");

    vm.eval(
        r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || root.appendChild(document.createElement('body'));
  body.innerHTML = '<iframe id="frame"></iframe>';
  const frame = document.getElementById('frame');
  frame.srcdoc = '<!doctype html><meta charset="utf-8"><h1>title</h1><p>paragraph</p>';
})()
"#,
    )
    .expect("child caret position setup should evaluate");

    assert!(
        vm.run_next_child_navigation_commit_body_for_test()
            .expect("typed child navigation-commit body should succeed")
            .is_some(),
        "the srcdoc Document must commit on its own owner turn"
    );

    publish_layout_for_test(&mut vm);
    let result = vm
        .eval(
            r#"
(() => {
  const frame = document.getElementById('frame');
  const frameDoc = frame.contentDocument;
  const h1 = frameDoc.querySelector('h1');
  const rect = h1.getBoundingClientRect();
  const pos = frameDoc.caretPositionFromPoint(rect.x + rect.width / 2, rect.y + rect.height / 2);
  return [
    rect.width > 0,
    rect.height > 0,
    h1.isConnected,
    pos instanceof frame.contentWindow.CaretPosition,
    !(pos instanceof CaretPosition),
    pos && pos.offsetNode === h1.firstChild,
    pos && pos.offset,
    frameDoc.nodeType,
    frameDoc.documentElement && frameDoc.documentElement.isConnected
  ].join('|');
})()
"#,
        )
        .expect("child caret position should evaluate");

    assert_eq!(result, "true|true|true|true|true|true|5|9|true");
}

#[test]
fn html_fragment_replacement_distinguishes_shadow_roots_from_inert_template_contents() {
    let mut vm = new_parsed_test_vm(
        "https://fragment-custom-elements.test/",
        "<!doctype html><html><head></head><body></body></html>",
    );
    let probe = include_str!("html_fragment_custom_elements.js");
    let result = vm
        .eval(&format!("JSON.stringify({probe})"))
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
}

#[test]
fn document_import_node_resolves_shadow_adopted_sheets_against_destination_document() {
    let mut vm = new_storage_test_vm("https://shadow-adopted-css-import.test/");

    let setup = vm
        .eval(
            r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.head) {
    document.documentElement.appendChild(document.createElement('head'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const importMap = document.createElement('script');
  importMap.type = 'importmap';
  importMap.textContent = JSON.stringify({
    imports: {
      foo: 'data:text/css,span{color:blue}',
      bar: 'data:text/css,span{text-decoration:underline}'
    }
  });
  document.head.appendChild(importMap);

  const frame = document.createElement('iframe');
  frame.srcdoc = `
    <!doctype html>
    <script type="importmap">
    { "imports": { "iframe-only": "data:text/css,span{color:green}", "shared": "data:text/css,span{color:green}" } }
    <\/script>
    <body>
      <div id="iframe-only-host">
        <template shadowrootmode="open" shadowrootclonable shadowrootadoptedstylesheets="iframe-only">
          <span id="t">iframe</span>
        </template>
      </div>
      <div id="shared-host">
        <template shadowrootmode="open" shadowrootclonable shadowrootadoptedstylesheets="shared">
          <span id="t">shared</span>
        </template>
      </div>
      <div id="nonclonable-host">
        <template shadowrootmode="open" shadowrootadoptedstylesheets="iframe-only">
          <span id="t">nonclonable</span>
        </template>
      </div>
    </body>
  `;
  document.body.appendChild(frame);
  globalThis.__shadowAdoptedImportFrame = frame;
  return 'ready';
})()
"#,
        )
        .expect("shadow adoptedStyleSheets import setup should evaluate");
    assert_eq!(setup, "ready");
    vm.drain_pending_child_frame_work_for_test();

    let result = vm
        .eval(
            r#"
(() => {
  const doc = globalThis.__shadowAdoptedImportFrame.contentDocument;
  const iframeOnly = doc.getElementById('iframe-only-host');
  const shared = doc.getElementById('shared-host');
  const nonclonable = doc.getElementById('nonclonable-host');
  const importedIframeOnly = document.importNode(iframeOnly, true);
  document.body.appendChild(importedIframeOnly);
  const importedShared = document.importNode(shared, true);
  const importedNonclonable = document.importNode(nonclonable, true);
  const importedIframeOnlyRoot = importedIframeOnly.shadowRoot;
  const importedSharedRoot = importedShared.shadowRoot;
  return [
    iframeOnly.shadowRoot.adoptedStyleSheets.length,
    iframeOnly.shadowRoot.clonable,
    shared.shadowRoot.adoptedStyleSheets.length,
    shared.shadowRoot.clonable,
    nonclonable.shadowRoot.adoptedStyleSheets.length,
    nonclonable.shadowRoot.clonable,
    !!importedIframeOnlyRoot,
    importedIframeOnlyRoot && importedIframeOnlyRoot.adoptedStyleSheets.length,
    !!importedSharedRoot,
    importedSharedRoot && importedSharedRoot.adoptedStyleSheets.length,
    importedNonclonable.shadowRoot === null
  ].join('|');
})()
"#,
        )
        .expect("shadow adoptedStyleSheets import probe should evaluate");

    assert_eq!(result, "1|true|1|true|1|false|true|0|true|0|true");
}

#[test]
fn declarative_shadow_adopted_stylesheets_fill_css_module_placeholder_from_cache() {
    let mut vm = new_storage_test_vm("https://shadow-adopted-css-module.test/page.html");

    let before = vm
        .eval(
            r#"
(() => {
  const wrapper = document.createElement('section');
  wrapper.setHTMLUnsafe(
    "<div id='host'>" +
      "<template shadowrootmode='open' shadowrootadoptedstylesheets='./module.css'>" +
        "<span id='test_element'>Test content</span>" +
      "</template>" +
    "</div>"
  );
  document.appendChild(wrapper);

  const root = document.getElementById('host').shadowRoot;
  const sheet = root.adoptedStyleSheets[0];
  window.placeholderSheet = sheet;
  return [
    root.adoptedStyleSheets.length,
    sheet.cssRules.length,
    getComputedStyle(root.getElementById('test_element')).color
  ].join('|');
})()
"#,
        )
        .expect("declarative adoptedStyleSheets should create a placeholder");

    assert_eq!(before, "1|0|rgb(0, 0, 0)");

    let css_url = url::Url::parse("https://shadow-adopted-css-module.test/module.css").unwrap();
    vm._context_host
        .borrow_mut()
        .record_css_module_text_for_url(&css_url, "span { color: green }".to_owned());

    let after = vm
        .eval(
            r#"
(() => {
  const root = document.getElementById('host').shadowRoot;
  const sheet = root.adoptedStyleSheets[0];
  return [
    sheet === window.placeholderSheet,
    root.adoptedStyleSheets.length,
    sheet.cssRules.length,
    sheet.cssRules[0].cssText,
    getComputedStyle(root.getElementById('test_element')).color
  ].join('|');
})()
"#,
        )
        .expect("cached CSS module text should fill the existing placeholder");

    assert_eq!(after, "true|1|1|span { color: green; }|rgb(0, 128, 0)");
}
#[test]
fn declarative_shadow_adopted_stylesheet_placeholder_survives_later_css_module_failure() {
    let mut vm = new_storage_test_vm("https://shadow-adopted-css-module.test/page.html");

    let created = vm
        .eval(
            r#"
(() => {
  const wrapper = document.createElement('section');
  wrapper.setHTMLUnsafe(
    "<div id='host'>" +
      "<template shadowrootmode='open' shadowrootadoptedstylesheets='./missing.css'>" +
        "<span>Test content</span>" +
      "</template>" +
    "</div>"
  );
  document.appendChild(wrapper);
  window.pendingDeclarativeRoot = document.getElementById('host').shadowRoot;
  return window.pendingDeclarativeRoot instanceof ShadowRoot;
})()
"#,
        )
        .expect("declarative shadow root should be exposed before CSS module completion");

    assert_eq!(created, "true");

    let css_url = url::Url::parse("https://shadow-adopted-css-module.test/missing.css").unwrap();
    vm._context_host
        .borrow_mut()
        .record_css_module_failure_for_url(&css_url);

    let after = vm
        .eval(
            r#"
(() => {
  const root = window.pendingDeclarativeRoot;
  const sheet = root.adoptedStyleSheets[0];
  return [
    root.adoptedStyleSheets.length,
    sheet && sheet.cssRules.length
  ].join('|');
})()
"#,
        )
        .expect("first declarative consumer should retain its placeholder after failure");

    assert_eq!(after, "1|0");
}

#[test]
fn child_document_snapshots_expose_declarative_shadow_roots() {
    let mut vm = new_parsed_test_vm(
        "https://shadow-root-child-documents.test/",
        "<!doctype html><html><body></body></html>",
    );

    vm.eval(
        r#"
(() => {
  const parent = document.body || document.documentElement || document;
  const srcdocFrame = document.createElement('iframe');
  parent.appendChild(srcdocFrame);
  srcdocFrame.srcdoc =
    '<div id="srcdoc-host"><template shadowrootmode="open">' +
    '<span class="content">srcdoc</span></template><p>light</p></div>';
  globalThis.__shadowSnapshotSrcdocFrame = srcdocFrame;

  const writeFrame = document.createElement('iframe');
  parent.appendChild(writeFrame);
  const writeDoc = writeFrame.contentDocument;
  writeDoc.open();
  writeDoc.write(
    '<div id="write-host"><template shadowrootmode="open">' +
    '<span class="content">write</span></template><p>Test</p></div>'
  );
  writeDoc.close();
  globalThis.__shadowSnapshotWriteHost = writeDoc.querySelector('#write-host');

  const noOpenFrame = document.createElement('iframe');
  parent.appendChild(noOpenFrame);
  noOpenFrame.contentDocument.write(
    '<div id="no-open-host"><template shadowrootmode="open"><slot></slot></template><p>NoOpen</p></div>'
  );
  globalThis.__shadowSnapshotNoOpenHost =
    noOpenFrame.contentDocument.querySelector('#no-open-host');

  const parserDoc = new DOMParser().parseFromString(
    '<div id="parser-host"><template shadowrootmode="open">' +
    '<span class="content">parser</span></template></div>',
    'text/html'
  );
  globalThis.__shadowSnapshotParserHost = parserDoc.querySelector('#parser-host');
})()
"#,
    )
    .expect("child document snapshot setup should evaluate");
    assert!(
        vm.run_next_child_navigation_commit_body_for_test()
            .expect("typed child navigation-commit body should succeed")
            .is_some(),
        "the srcdoc snapshot Document must commit on its own owner turn"
    );

    publish_layout_for_test(&mut vm);
    let result = vm
        .eval(
            r#"
(() => {
  const srcdocHost = globalThis.__shadowSnapshotSrcdocFrame.contentDocument
    .querySelector('#srcdoc-host');
  const writeHost = globalThis.__shadowSnapshotWriteHost;
  const noOpenHost = globalThis.__shadowSnapshotNoOpenHost;
  const parserHost = globalThis.__shadowSnapshotParserHost;

  return [
    !!srcdocHost.shadowRoot,
    srcdocHost.shadowRoot.querySelector('.content').textContent,
    srcdocHost.querySelector('template') === null,
    srcdocHost.innerText,
    !!writeHost.shadowRoot,
    writeHost.shadowRoot.querySelector('.content').textContent,
    writeHost.querySelector('template') === null,
    writeHost.innerText,
    !!noOpenHost.shadowRoot,
    noOpenHost.innerText,
    !parserHost.shadowRoot,
    !!parserHost.querySelector('template'),
    parserHost.querySelector('template').content.querySelector('.content').textContent
  ].join('|');
})()
"#,
        )
        .expect("child document snapshots should expose declarative shadow roots");

    assert_eq!(
        result,
        "true|srcdoc|true||true|write|true||true|NoOpen|true|true|parser"
    );
}
#[test]
fn declarative_shadow_root_reference_target_reflects_template_attribute() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-root-reference-target-declarative.test/",
        r#"<!doctype html>
<div id="host1"><template shadowrootmode="open"></template></div>
<div id="host2"><template shadowrootmode="open" shadowrootreferencetarget></template></div>
<div id="host3"><template shadowRootMode="open" shadowRootReferenceTarget="targetID"></template></div>
"#,
    );

    let result = vm
        .eval(
            r#"
[
  document.querySelector('#host1').shadowRoot.referenceTarget === null,
  document.querySelector('#host2').shadowRoot.referenceTarget,
  document.querySelector('#host3').shadowRoot.referenceTarget
].join('|')
"#,
        )
        .expect("declarative ShadowRoot referenceTarget should reflect parser state");

    assert_eq!(result, "true||targetID");
}
#[test]
fn labels_follow_shadow_root_reference_target_chain() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-root-reference-target-labels.test/",
        r#"<!doctype html>
<label id="direct-label" for="x-direct">Direct</label>
<x-direct id="x-direct">
  <template shadowrootmode="open" shadowrootreferencetarget="direct-input">
    <input id="direct-input">
  </template>
</x-direct>
<label id="nested-label" for="x-outer">Nested</label>
<x-outer id="x-outer">
  <template shadowrootmode="open" shadowrootreferencetarget="x-inner">
    <x-inner id="x-inner">
      <template shadowrootmode="open" shadowrootreferencetarget="nested-input">
        <input id="nested-input">
      </template>
    </x-inner>
  </template>
</x-outer>
<label id="empty-label" for="x-empty">Empty</label>
<x-empty id="x-empty">
  <template shadowrootmode="open" shadowrootreferencetarget="">
    <input id="empty-input">
  </template>
</x-empty>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  const directLabel = document.getElementById('direct-label');
  const directHost = document.getElementById('x-direct');
  const directInput = directHost.shadowRoot.getElementById('direct-input');
  const nestedLabel = document.getElementById('nested-label');
  const outer = document.getElementById('x-outer');
  const inner = outer.shadowRoot.getElementById('x-inner');
  const nestedInput = inner.shadowRoot.getElementById('nested-input');
  const emptyLabel = document.getElementById('empty-label');
  const emptyHost = document.getElementById('x-empty');
  const emptyInput = emptyHost.shadowRoot.getElementById('empty-input');

  const initial = [
    directLabel.control === directHost,
    Array.from(directInput.labels).map(label => label.id).join(','),
    nestedLabel.control === outer,
    Array.from(nestedInput.labels).map(label => label.id).join(','),
    emptyLabel.control === null,
    Array.from(emptyInput.labels).length
  ].join('|');

  directHost.shadowRoot.referenceTarget = null;
  const afterNull = [
    directLabel.control === null,
    Array.from(directInput.labels).length
  ].join('|');

  directHost.shadowRoot.referenceTarget = 'direct-input';
  const afterRestore = [
    directLabel.control === directHost,
    Array.from(directInput.labels).map(label => label.id).join(',')
  ].join('|');

  return [initial, afterNull, afterRestore].join(';');
})()
"#,
        )
        .expect("labels should resolve through ShadowRoot referenceTarget");

    assert_eq!(
        result,
        "true|direct-label|true|nested-label|true|0;true|0;true|direct-label"
    );
}
#[test]
fn labels_include_shadow_tree_and_implicit_reference_targets() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-root-reference-target-label-descendant.test/",
        r#"<!doctype html>
<label id="implicit-label">
  Implicit
  <x-implicit id="x-implicit">
    <template shadowrootmode="open" shadowrootreferencetarget="implicit-input">
      <input id="implicit-input">
    </template>
  </x-implicit>
</label>
<label id="outer-label" for="x-outer">Outer</label>
<x-outer id="x-outer">
  <template shadowrootmode="open" shadowrootreferencetarget="x-inner">
    <label id="middle-label" for="x-inner">Middle</label>
    <x-inner id="x-inner">
      <template shadowrootmode="open" shadowrootreferencetarget="deep-input">
        <label id="deep-label" for="deep-input">Deep</label>
        <input id="deep-input">
      </template>
    </x-inner>
  </template>
</x-outer>
<label id="tail-label" for="x-outer">Tail</label>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  const implicitHost = document.getElementById('x-implicit');
  const implicitInput = implicitHost.shadowRoot.getElementById('implicit-input');
  const outer = document.getElementById('x-outer');
  const inner = outer.shadowRoot.getElementById('x-inner');
  const deepInput = inner.shadowRoot.getElementById('deep-input');
  const middleLabel = outer.shadowRoot.getElementById('middle-label');
  const container = document.createElement('div');
  const disconnectedLabel = document.createElement('label');
  disconnectedLabel.id = 'disconnected-label';
  disconnectedLabel.htmlFor = 'disconnected-input';
  const disconnectedInput = document.createElement('input');
  disconnectedInput.id = 'disconnected-input';

  const initial = [
    Array.from(implicitInput.labels).map(label => label.id).join(','),
    Array.from(deepInput.labels).map(label => label.id).join(','),
    middleLabel.control === inner
  ].join('|');

  implicitHost.shadowRoot.referenceTarget = null;
  const afterNull = Array.from(implicitInput.labels).length;
  const beforeDisconnectedInsert = Array.from(disconnectedInput.labels).length;
  container.append(disconnectedLabel, disconnectedInput);
  const afterDisconnectedInsert = Array.from(disconnectedInput.labels).map(label => label.id).join(',');

  return `${initial};${afterNull};${beforeDisconnectedInsert};${afterDisconnectedInsert}`;
})()
"#,
        )
        .expect("labels should include shadow tree labels and implicit reference targets");

    assert_eq!(
        result,
        "implicit-label|outer-label,middle-label,deep-label,tail-label|true;0;0;disconnected-label"
    );
}
#[test]
fn form_and_list_idrefs_follow_shadow_root_reference_target_chain() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-root-reference-target-form-list.test/",
        r#"<!doctype html>
<button id="reset-button" type="reset" form="x-form"></button>
<x-form id="x-form">
  <template shadowrootmode="open" shadowrootreferencetarget="real-form">
    <form id="real-form">
      <input id="owned-input" name="owned" value="default value">
    </form>
  </template>
</x-form>
<input id="external-input" name="external" form="x-form">
<select id="external-select" name="choice" form="x-form">
  <option id="external-option">one</option>
</select>
<input id="list-input" list="x-list">
<x-list id="x-list">
  <template shadowrootmode="open" shadowrootreferencetarget="real-list">
    <datalist id="real-list"><option value="one"></option></datalist>
  </template>
</x-list>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  const formHost = document.getElementById('x-form');
  const realForm = formHost.shadowRoot.getElementById('real-form');
  const ownedInput = realForm.querySelector('#owned-input');
  const resetButton = document.getElementById('reset-button');
  const externalInput = document.getElementById('external-input');
  const externalSelect = document.getElementById('external-select');
  const externalOption = document.getElementById('external-option');
  const listHost = document.getElementById('x-list');
  const listInput = document.getElementById('list-input');
  const realList = listHost.shadowRoot.getElementById('real-list');

  ownedInput.value = 'changed value';
  const elements = Array.from(realForm.elements).map(element => element.id).join(',');
  const initial = [
    externalInput.form === formHost,
    externalSelect.form === formHost,
    externalOption.form === realForm,
    elements.includes('reset-button'),
    elements.includes('external-input'),
    elements.includes('external-select'),
    elements.includes('owned-input'),
    realForm.elements.length,
    listInput.list === listHost
  ].join('|');

  resetButton.click();
  const afterReset = ownedInput.value;

  formHost.shadowRoot.referenceTarget = null;
  listHost.shadowRoot.referenceTarget = null;
  const afterNull = [
    externalInput.form === null,
    externalSelect.form === null,
    externalOption.form === null,
    listInput.list === null
  ].join('|');

  formHost.shadowRoot.referenceTarget = 'real-form';
  listHost.shadowRoot.referenceTarget = 'real-list';
  listInput.list = document.createElement('datalist');
  const afterRestore = [
    externalInput.form === formHost,
    externalSelect.form === formHost,
    externalOption.form === realForm,
    listInput.list === listHost
  ].join('|');

  formHost.shadowRoot.referenceTarget = '';
  listHost.shadowRoot.referenceTarget = '';
  const afterEmpty = [
    externalInput.form === null,
    listInput.list === null
  ].join('|');

  return [initial, afterReset, afterNull, afterRestore, afterEmpty].join(';');
})()
"#,
        )
        .expect("form and list IDREFs should resolve through ShadowRoot referenceTarget");

    assert_eq!(
        result,
        "true|true|true|true|true|true|true|4|true;default value;true|true|true|true;true|true|true|true;true|true"
    );
}
#[test]
fn form_elements_include_face_and_shadow_reference_targets_in_tree_order() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-root-reference-target-form-elements.test/",
        r#"<!doctype html>
<form-associated-custom-button id="custom-button" form="fancy-form"></form-associated-custom-button>
<fancy-form id="fancy-form">
  <template shadowrootmode="open" shadowrootreferencetarget="real-form">
    <form id="real-form">
      <input id="owned-input">
      <form-associated-custom-button id="custom-button-in-shadow"></form-associated-custom-button>
    </form>
  </template>
</fancy-form>
<button id="reset-button" type="reset" form="outer-form"></button>
<outer-form id="outer-form">
  <template shadowrootmode="open" shadowrootreferencetarget="nested-element">
    <nested-element id="nested-element">
      <template shadowrootmode="open" shadowrootreferencetarget="nested-real-form">
        <form id="nested-real-form">
          <input id="nested-input">
        </form>
      </template>
    </nested-element>
    <button id="button-in-shadow" form="nested-element"></button>
  </template>
</outer-form>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  class FormAssociatedCustomButton extends HTMLElement {
    static formAssociated = true;
    constructor() {
      super();
      this.attachInternals();
      this.attachShadow({ mode: 'open' }).innerHTML = '<button id="internal-button"></button>';
    }
  }
  customElements.define('form-associated-custom-button', FormAssociatedCustomButton);

  const fancyForm = document.getElementById('fancy-form');
  const realForm = fancyForm.shadowRoot.getElementById('real-form');
  const customOrder = Array.from(realForm.elements).map(element => element.id).join(',');

  const outerForm = document.getElementById('outer-form');
  const nestedElement = outerForm.shadowRoot.getElementById('nested-element');
  const nestedRealForm = nestedElement.shadowRoot.getElementById('nested-real-form');
  const initialNestedOrder = Array.from(nestedRealForm.elements).map(element => element.id).join(',');
  outerForm.shadowRoot.getElementById('button-in-shadow').remove();
  const newButton = document.createElement('button');
  newButton.id = 'new-button-in-shadow';
  newButton.setAttribute('form', 'nested-element');
  nestedElement.parentNode.insertBefore(newButton, nestedElement);
  const afterInsertOrder = Array.from(nestedRealForm.elements).map(element => element.id).join(',');

  return `${customOrder};${initialNestedOrder};${afterInsertOrder}`;
})()
"#,
        )
        .expect("form.elements should include FACE and reference-target controls in tree order");

    assert_eq!(
        result,
        "custom-button,owned-input,custom-button-in-shadow;reset-button,nested-input,button-in-shadow;reset-button,new-button-in-shadow,nested-input"
    );
}
#[test]
fn command_events_follow_reference_target_source_path() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-reference-target-command-events.test/",
        r#"<!doctype html>
<x-component id="outerA">
  <template shadowrootmode="open">
    <button id="button" command="--foo" commandfor="middleA">Do Foo</button>
    <x-component id="middleA">
      <template shadowrootmode="open" shadowrootreferencetarget="innerA">
        <x-component id="innerA">
          <template shadowrootmode="open" shadowrootreferencetarget="targetDiv">
            <div id="targetDiv"></div>
          </template>
        </x-component>
      </template>
    </x-component>
  </template>
</x-component>
<x-component id="outerB">
  <template shadowrootmode="open">
    <div id="targetDiv"></div>
    <x-component id="middleB">
      <template shadowrootmode="open" shadowrootreferencetarget="innerB">
        <x-component id="innerB">
          <template shadowrootmode="open" shadowrootreferencetarget="button">
            <button id="button" command="--foo">Do Foo</button>
          </template>
        </x-component>
      </template>
    </x-component>
  </template>
</x-component>
<x-component id="outerF">
  <template shadowrootmode="open">
    <button id="button">Do Foo</button>
    <x-component id="middleF">
      <template shadowrootmode="open">
        <x-component id="innerF">
          <template shadowrootmode="open">
            <div id="targetDiv">Target div</div>
          </template>
        </x-component>
      </template>
    </x-component>
  </template>
</x-component>
<x-component id="outerI">
  <template shadowrootmode="open">
    <button id="button" type="submit" form="middleI">Submit</button>
    <x-component id="middleI">
      <template shadowrootmode="open" shadowrootreferencetarget="innerI">
        <x-component id="innerI">
          <template shadowrootmode="open" shadowrootreferencetarget="targetForm">
            <form id="targetForm"></form>
          </template>
        </x-component>
      </template>
    </x-component>
  </template>
</x-component>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  const label = (node) => {
    if (node === window) return 'window';
    if (node === document) return '#document';
    return node.id || node.nodeName;
  };

  const outerA = document.getElementById('outerA');
  const buttonA = outerA.shadowRoot.getElementById('button');
  const middleA = outerA.shadowRoot.getElementById('middleA');
  const innerA = middleA.shadowRoot.getElementById('innerA');
  const targetA = innerA.shadowRoot.getElementById('targetDiv');
  const seenA = [];
  targetA.addEventListener('command', (event) => {
    seenA.push(`target:${event instanceof CommandEvent}:${event.target === targetA}:${event.source === buttonA}:${event.composedPath().map(label).join(',')}`);
  });
  middleA.addEventListener('command', (event) => {
    seenA.push(`middle:${event.target === middleA}:${event.source === buttonA}`);
  });
  outerA.addEventListener('command', () => seenA.push('outer-unexpected'));
  innerA.addEventListener('command', () => seenA.push('inner-unexpected'));
  buttonA.click();

  const outerB = document.getElementById('outerB');
  const targetB = outerB.shadowRoot.getElementById('targetDiv');
  const middleB = outerB.shadowRoot.getElementById('middleB');
  const innerB = middleB.shadowRoot.getElementById('innerB');
  const buttonB = innerB.shadowRoot.getElementById('button');
  buttonB.commandForElement = targetB;
  const seenB = [];
  targetB.addEventListener('command', (event) => {
    seenB.push(`target:${event instanceof CommandEvent}:${event.target === targetB}:${event.source === middleB}:${event.composedPath().map(label).join(',')}`);
  });
  middleB.addEventListener('command', () => seenB.push('middle-unexpected'));
  innerB.addEventListener('command', () => seenB.push('inner-unexpected'));
  outerB.addEventListener('command', () => seenB.push('outer-unexpected'));
  buttonB.click();

  const outerF = document.getElementById('outerF');
  const buttonF = outerF.shadowRoot.getElementById('button');
  const middleF = outerF.shadowRoot.getElementById('middleF');
  const innerF = middleF.shadowRoot.getElementById('innerF');
  const targetF = innerF.shadowRoot.getElementById('targetDiv');
  const seenF = [];
  targetF.addEventListener('command', (event) => {
    seenF.push(`target:${event instanceof CommandEvent}:${event.target === targetF}:${event.source === buttonF}:${event.composedPath().map(label).join(',')}`);
  });
  middleF.addEventListener('command', (event) => {
    seenF.push(`middle:${event.target === middleF}:${event.source === buttonF}`);
  });
  targetF.dispatchEvent(new CommandEvent('command', { source: buttonF }));

  const outerI = document.getElementById('outerI');
  const buttonI = outerI.shadowRoot.getElementById('button');
  const middleI = outerI.shadowRoot.getElementById('middleI');
  const innerI = middleI.shadowRoot.getElementById('innerI');
  const targetForm = innerI.shadowRoot.getElementById('targetForm');
  const seenI = [];
  targetForm.addEventListener('submit', (event) => {
    event.preventDefault();
    seenI.push(`target:${event instanceof SubmitEvent}:${event.target === targetForm}:${event.submitter === buttonI}:${event.composedPath().map(label).join(',')}`);
  });
  middleI.addEventListener('submit', (event) => {
    seenI.push(`middle:${event.target === middleI}:${event.submitter === buttonI}`);
  });
  innerI.addEventListener('submit', () => seenI.push('inner-unexpected'));
  outerI.addEventListener('submit', () => seenI.push('outer-unexpected'));
  buttonI.click();

  return [seenA.join('|'), seenB.join('|'), seenF.join('|'), seenI.join('|')].join(';');
})()
"#,
        )
        .expect("command events should follow source scoped shadow paths");

    assert_eq!(
        result,
        "target:true:true:true:targetDiv,#document-fragment,middleA,#document-fragment|middle:true:true;\
target:true:true:true:targetDiv,#document-fragment;\
target:true:true:true:targetDiv,#document-fragment,middleF,#document-fragment|middle:true:true;\
target:true:true:true:targetForm,#document-fragment,middleI,#document-fragment|middle:true:true"
    );
}
#[tokio::test]
async fn toggle_and_interest_events_follow_reference_target_source_path() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_streamed_parser_page_task_executor_test_vm(
        "https://shadow-reference-target-toggle-interest-events.test/",
        r#"<!doctype html>
<x-component id="outerG">
  <template shadowrootmode="open">
    <button id="button" popovertarget="middleG">Toggle</button>
    <x-component id="middleG">
      <template shadowrootmode="open" shadowrootreferencetarget="innerG">
        <x-component id="innerG">
          <template shadowrootmode="open" shadowrootreferencetarget="targetDiv">
            <div id="targetDiv" popover></div>
          </template>
        </x-component>
      </template>
    </x-component>
  </template>
</x-component>
<x-component id="outerJ">
  <template shadowrootmode="open">
    <button id="button" interestfor="middleJ">Interest</button>
    <x-component id="middleJ">
      <template shadowrootmode="open" shadowrootreferencetarget="innerJ">
        <x-component id="innerJ">
          <template shadowrootmode="open" shadowrootreferencetarget="targetDiv">
            <div id="targetDiv"></div>
          </template>
        </x-component>
      </template>
    </x-component>
  </template>
</x-component>
<button id="otherFocusTarget">Other</button>
"#,
        &loader,
    );

    vm
        .eval(
            r#"
(() => {
  const label = (node) => {
    if (node === window) return 'window';
    if (node === document) return '#document';
    return node.id || node.nodeName;
  };

  const outerG = document.getElementById('outerG');
  const buttonG = outerG.shadowRoot.getElementById('button');
  const middleG = outerG.shadowRoot.getElementById('middleG');
  const innerG = middleG.shadowRoot.getElementById('innerG');
  const targetG = innerG.shadowRoot.getElementById('targetDiv');
  globalThis.__lmReferenceTargetSeenG = [];
  const seenG = globalThis.__lmReferenceTargetSeenG;
  globalThis.__lmReferenceTargetToggleSeenG = [];
  const toggleSeenG = globalThis.__lmReferenceTargetToggleSeenG;
  globalThis.__lmReferenceTargetToggleStatesG = [];
  const recordBeforeG = (entry) => {
    seenG.push(entry);
    toggleSeenG.push(entry);
  };
  targetG.addEventListener('beforetoggle', (event) => {
    if (event.newState === 'open') {
      recordBeforeG(`before-target:${event instanceof ToggleEvent}:${event.target === targetG}:${event.source === buttonG}:${event.oldState}:${event.newState}:${event.composedPath().map(label).join(',')}`);
    }
  });
  middleG.addEventListener('beforetoggle', (event) => {
    if (event.newState === 'open') {
      recordBeforeG(`before-middle:${event.target === middleG}:${event.source === buttonG}`);
    }
  });
  targetG.addEventListener('toggle', (event) => {
    globalThis.__lmReferenceTargetToggleStatesG.push(
      `${event.oldState}->${event.newState}`
    );
    if (event.newState === 'open') {
      toggleSeenG.push(`toggle-target:${event instanceof ToggleEvent}:${event.target === targetG}:${event.source === buttonG}:${event.oldState}:${event.newState}:${event.composedPath().map(label).join(',')}`);
    }
  });
  middleG.addEventListener('toggle', (event) => {
    if (event.newState === 'open') {
      toggleSeenG.push(`toggle-middle:${event.target === middleG}:${event.source === buttonG}`);
    }
  });
  outerG.addEventListener('beforetoggle', () => recordBeforeG('outer-before-unexpected'));
  innerG.addEventListener('beforetoggle', () => recordBeforeG('inner-before-unexpected'));
  outerG.addEventListener('toggle', () => toggleSeenG.push('outer-toggle-unexpected'));
  innerG.addEventListener('toggle', () => toggleSeenG.push('inner-toggle-unexpected'));
  globalThis.__lmReferenceTargetButtonG = buttonG;
  buttonG.click();

  const outerJ = document.getElementById('outerJ');
  const buttonJ = outerJ.shadowRoot.getElementById('button');
  const middleJ = outerJ.shadowRoot.getElementById('middleJ');
  const innerJ = middleJ.shadowRoot.getElementById('innerJ');
  const targetJ = innerJ.shadowRoot.getElementById('targetDiv');
  const otherFocusTarget = document.getElementById('otherFocusTarget');
  globalThis.__lmReferenceTargetSeenJ = [];
  const seenJ = globalThis.__lmReferenceTargetSeenJ;
  globalThis.__lmReferenceTargetToggleStatesJ = [];
  targetJ.addEventListener('toggle', (event) => {
    globalThis.__lmReferenceTargetToggleStatesJ.push(
      `${event.oldState}->${event.newState}`
    );
  });
  targetJ.addEventListener('interest', (event) => {
    seenJ.push(`interest-target:${event instanceof InterestEvent}:${event.target === targetJ}:${event.source === buttonJ}:${event.composedPath().map(label).join(',')}`);
  });
  middleJ.addEventListener('interest', (event) => {
    seenJ.push(`interest-middle:${event.target === middleJ}:${event.source === buttonJ}`);
  });
  targetJ.addEventListener('loseinterest', (event) => {
    seenJ.push(`lose-target:${event instanceof InterestEvent}:${event.target === targetJ}:${event.source === buttonJ}:${event.composedPath().map(label).join(',')}`);
  });
  middleJ.addEventListener('loseinterest', (event) => {
    seenJ.push(`lose-middle:${event.target === middleJ}:${event.source === buttonJ}`);
  });
  outerJ.addEventListener('interest', () => seenJ.push('outer-interest-unexpected'));
  innerJ.addEventListener('interest', () => seenJ.push('inner-interest-unexpected'));
  outerJ.addEventListener('loseinterest', () => seenJ.push('outer-lose-unexpected'));
  innerJ.addEventListener('loseinterest', () => seenJ.push('inner-lose-unexpected'));
  globalThis.__lmReferenceTargetButtonJ = buttonJ;
  globalThis.__lmReferenceTargetOtherFocusTarget = otherFocusTarget;

  return [seenG.join('|'), seenJ.join('|')].join(';');
})()
"#,
        )
        .expect("toggle and interest events should follow source scoped shadow paths");

    assert!(
        vm.run_one_dom_manipulation_task_executor_turn(
            PageDomManipulationTestFamily::ElementToggle,
            &loader,
        )
        .await
        .expect("first queued reference-target toggle task should run")
    );

    vm.eval(
        r#"
(() => {
  globalThis.__lmReferenceTargetButtonG.click();
  globalThis.__lmReferenceTargetButtonJ.focus();
  globalThis.__lmReferenceTargetOtherFocusTarget.focus();
})()
"#,
    )
    .expect("second reference-target interaction should evaluate");

    assert!(
        vm.run_one_dom_manipulation_task_executor_turn(
            PageDomManipulationTestFamily::ElementToggle,
            &loader,
        )
        .await
        .expect("second queued reference-target toggle task should run")
    );

    let result = vm
        .eval(
            r#"
(() => [
  globalThis.__lmReferenceTargetSeenG.join('|'),
  globalThis.__lmReferenceTargetSeenJ.join('|')
].join(';'))()
"#,
        )
        .expect("reference target event log should evaluate");

    assert_eq!(
        result,
        "before-target:true:true:true:closed:open:targetDiv,#document-fragment,middleG,#document-fragment|before-middle:true:true;\
interest-target:true:true:true:targetDiv,#document-fragment,middleJ,#document-fragment|interest-middle:true:true|\
lose-target:true:true:true:targetDiv,#document-fragment,middleJ,#document-fragment|lose-middle:true:true"
    );

    assert!(
        vm.run_one_dom_manipulation_task_executor_turn(
            PageDomManipulationTestFamily::ElementToggle,
            &loader,
        )
        .await
        .expect("third queued reference-target toggle task should run")
    );
    assert!(
        !vm.run_one_dom_manipulation_task_executor_turn(
            PageDomManipulationTestFamily::ElementToggle,
            &loader,
        )
        .await
        .expect("reference-target toggle source should then be drained")
    );

    let after_toggle = vm
        .eval("globalThis.__lmReferenceTargetToggleSeenG.join('|')")
        .expect("queued reference-target popover toggle should be observable");
    assert_eq!(
        after_toggle,
        "before-target:true:true:true:closed:open:targetDiv,#document-fragment,middleG,#document-fragment|before-middle:true:true|\
toggle-target:true:true:true:closed:open:targetDiv,#document-fragment,middleG,#document-fragment|toggle-middle:true:true"
    );
    assert_eq!(
        vm.eval(
            "[globalThis.__lmReferenceTargetToggleStatesG.join('|'), \
              globalThis.__lmReferenceTargetToggleStatesJ.join('|')].join(';')"
        )
        .expect("reference-target toggle state log should evaluate"),
        "closed->open|open->closed;closed->open",
        "the three selected production tasks should belong to the command and interest popovers"
    );
}
#[test]
fn interest_for_element_focus_popover_respects_reference_target_states() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-interestfor-popover.test/",
        r#"<!doctype html>
<button id="button">Interest</button>
<button id="other">Other</button>
<x-popover id="host" popover>
  <template shadowrootmode="open" shadowrootreferencetarget="popover">
    <div id="popover" popover></div>
  </template>
</x-popover>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  const button = document.getElementById('button');
  const other = document.getElementById('other');
  const host = document.getElementById('host');
  const popover = host.shadowRoot.getElementById('popover');
  button.interestForElement = host;

  let hostOpen = 0;
  let popoverOpen = 0;
  host.addEventListener('beforetoggle', (event) => {
    if (event.composedPath()[0] === host && event.newState === 'open') ++hostOpen;
  });
  popover.addEventListener('beforetoggle', (event) => {
    if (event.composedPath()[0] === popover && event.newState === 'open') ++popoverOpen;
  });

  button.focus();
  other.focus();
  button.focus();
  other.focus();
  host.shadowRoot.referenceTarget = null;
  button.focus();
  other.focus();
  host.shadowRoot.referenceTarget = '';
  button.focus();

  return `${button.interestForElement === host}|${popoverOpen}|${hostOpen}`;
})()
"#,
        )
        .expect("interestForElement focus popover should respect referenceTarget state");

    assert_eq!(result, "false|1|1");
}
#[test]
fn tab_key_default_action_follows_shadow_slot_focus_order() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-focus-navigation.test/",
        r#"<!doctype html>
<input id="i0" tabindex="0">
<div id="x-foo">
  <input id="i2" slot="s2" tabindex="2">
  <input id="i1" slot="s2" tabindex="1">
  <template shadowrootmode="open">
    <input id="j1" tabindex="1">
    <slot id="s1" name="s1">
      <input id="k0" tabindex="0">
      <input id="k1" tabindex="1">
      <slot id="s2" name="s2"></slot>
      <slot id="s3" name="s3">
        <input id="l1">
      </slot>
      <div id="x-bar" tabindex="2">
        <template shadowrootmode="open">
          <input id="m2" tabindex="2">
          <input id="m1" tabindex="1">
        </template>
      </div>
    </slot>
    <input id="j2" tabindex="2">
  </template>
</div>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  function innermostActive(element = document.activeElement) {
    while (element && element.shadowRoot && element.shadowRoot.activeElement) {
      element = element.shadowRoot.activeElement;
    }
    return element;
  }
  function pressTab(shiftKey = false) {
    __moliDispatchTrustedKey('keydown', 'Tab', 'Tab', false, false, false, shiftKey);
  }

  document.getElementById('i0').focus();
  const seen = [];
  for (let i = 0; i < 10; i++) {
    pressTab();
    seen.push(innermostActive().id);
  }
  pressTab(true);
  const reverse = innermostActive().id;
  return `${seen.join(',')}|${reverse}`;
})()
"#,
        )
        .expect("Tab default action should navigate shadow slot focus order");

    assert_eq!(result, "j1,j2,k1,x-bar,m1,m2,k0,i1,i2,l1|i2");
}
#[test]
fn tab_key_uses_slot_tabindex_as_scope_without_focusing_slot() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-focus-slot-scope.test/",
        r#"<!doctype html>
<div id="host">
  <div id="i2" slot="slot5" tabindex="4"></div>
  <template shadowrootmode="open">
    <slot name="slot1">
      <div id="i5" tabindex="0"></div>
      <div id="i4" tabindex="2"></div>
    </slot>
    <slot name="slot2" id="x1" tabindex="3">
      <div id="i3" tabindex="10"></div>
    </slot>
    <slot name="slot3" id="x2" tabindex="0">
      <div id="i6" tabindex="1"></div>
      <div id="i7" tabindex="1"></div>
    </slot>
    <slot name="slot4" id="x3" tabindex="1">
      <div id="i1" tabindex="5"></div>
    </slot>
    <slot name="slot5" id="x5" tabindex="2">
      <div id="ignored" tabindex="1"></div>
    </slot>
    <slot name="slot7" id="x7" tabindex="-1">
      <div id="skipped" tabindex="1"></div>
    </slot>
  </template>
</div>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  function innermostActive(element = document.activeElement) {
    while (element && element.shadowRoot && element.shadowRoot.activeElement) {
      element = element.shadowRoot.activeElement;
    }
    return element;
  }
  function pressTab(shiftKey = false) {
    __moliDispatchTrustedKey('keydown', 'Tab', 'Tab', false, false, false, shiftKey);
  }
  const seen = [];
  for (let i = 0; i < 7; i++) {
    pressTab();
    seen.push((innermostActive() && innermostActive().id) || '');
  }
  pressTab(true);
  return `${seen.join(',')}|${innermostActive() && innermostActive().id}`;
})()
"#,
        )
        .expect("slot tabindex should order its focus scope without focusing the slot itself");

    assert_eq!(result, "i1,i2,i3,i4,i5,i6,i7|i6");
}
#[test]
fn tab_key_focuses_slot_with_generated_box() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-focus-slot-box.test/",
        r#"<!doctype html>
<div id="host">
  <template shadowrootmode="open">
    <slot id="slot" tabindex="0" style="display: inline-block;"></slot>
  </template>
  Content
</div>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  __moliDispatchTrustedKey('keydown', 'Tab', 'Tab', false, false, false, false);
  const host = document.getElementById('host');
  return host.shadowRoot.activeElement === host.shadowRoot.getElementById('slot');
})()
"#,
        )
        .expect("slot with a generated box should be sequentially focusable");

    assert_eq!(result, "true");
}
#[test]
fn tab_key_focuses_stylesheet_styled_slot_with_generated_box() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-focus-slot-stylesheet-box.test/",
        r#"<!doctype html>
<div id="host">
  <template shadowrootmode="open">
    <style>.focusable-slot { display: flex; }</style>
    <slot id="slot" class="focusable-slot" tabindex="0"></slot>
  </template>
  Content
</div>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  __moliDispatchTrustedKey('keydown', 'Tab', 'Tab', false, false, false, false);
  const host = document.getElementById('host');
  return [
    getComputedStyle(host.shadowRoot.getElementById('slot')).display,
    host.shadowRoot.activeElement === host.shadowRoot.getElementById('slot')
  ].join('|');
})()
"#,
        )
        .expect("slot styled from a shadow stylesheet should generate a focusable box");

    assert_eq!(result, "flex|true");
}
#[test]
fn tab_key_follows_nested_shadow_focus_scope_order() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-focus-nested-scope.test/",
        r#"<!doctype html>
<input id="i0" tabindex="0">
<div id="x-foo">
  <input id="i2" slot="s1" tabindex="2">
  <input id="i1" slot="s1" tabindex="1">
  <template shadowrootmode="open">
    <div id="x-bar" tabindex="4">
      <input id="j1" slot="s2" tabindex="1">
      <slot id="s1" name="s1" slot="s2"></slot>
      <input id="j0" slot="s2" tabindex="0">
      <input id="j3" slot="s2" tabindex="2">
      <div id="j4" slot="s2" tabindex="3">
        <input id="j2" tabindex="1">
      </div>
      <template shadowrootmode="open">
        <input id="k0" tabindex="0">
        <slot id="s2" name="s2"></slot>
        <input id="k1" tabindex="1">
      </template>
    </div>
    <input id="j6" tabindex="4">
    <input id="j5" tabindex="3">
  </template>
</div>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  function innermostActive(element = document.activeElement) {
    while (element && element.shadowRoot && element.shadowRoot.activeElement) {
      element = element.shadowRoot.activeElement;
    }
    return element;
  }
  function pressTab(shiftKey = false) {
    __moliDispatchTrustedKey('keydown', 'Tab', 'Tab', false, false, false, shiftKey);
  }
  document.getElementById('i0').focus();
  const seen = [];
  for (let i = 0; i < 12; i++) {
    pressTab();
    seen.push((innermostActive() && innermostActive().id) || '');
  }
  pressTab(true);
  return `${seen.join(',')}|${innermostActive() && innermostActive().id}`;
})()
"#,
        )
        .expect("Tab default action should navigate nested shadow focus scope order");

    assert_eq!(result, "j5,x-bar,k1,k0,j1,j2,j3,j4,i1,i2,j0,j6|j0");
}
#[test]
fn tab_key_skips_scroll_host_with_shadow_focusable_descendant() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-scroll-descendant.test/",
        r#"<!doctype html>
<div id="scroller" style="overflow: auto; width: 1px; height: 1px">
  <template shadowrootmode="open">
    <button id="inner">Inner</button>
  </template>
</div>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  function innermostActive(element = document.activeElement) {
    while (element && element.shadowRoot && element.shadowRoot.activeElement)
      element = element.shadowRoot.activeElement;
    return element;
  }
  __moliDispatchTrustedKey('keydown', 'Tab', 'Tab', false, false, false, false);
  return innermostActive() && innermostActive().id;
})()
"#,
        )
        .expect("scroll host with shadow focusable descendant should not take Tab first");

    assert_eq!(result, "inner");
}
#[test]
fn blur_on_non_delegates_shadow_host_does_not_clear_inner_focus() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-host-blur.test/",
        r#"<!doctype html>
<div id="host">
  <template shadowrootmode="open">
    <input id="inner">
  </template>
</div>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  const host = document.getElementById('host');
  const inner = host.shadowRoot.getElementById('inner');
  inner.focus();
  host.blur();
  return host.shadowRoot.activeElement && host.shadowRoot.activeElement.id;
})()
"#,
        )
        .expect("non-delegates host blur should not clear focused shadow child");

    assert_eq!(result, "inner");
}
#[test]
fn tab_key_follows_nested_shadow_focus_pairwise_navigation() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-focus-pairwise-scope.test/",
        r#"<!doctype html>
<input id="i0" tabindex="0">
<div id="x-foo">
  <input id="i2" slot="s1" tabindex="2">
  <input id="i1" slot="s1" tabindex="1">
  <template data-mode="open">
    <div id="x-bar" tabindex="4">
      <input id="j1" slot="s2" tabindex="1">
      <slot id="s1" name="s1" slot="s2"></slot>
      <input id="j0" slot="s2" tabindex="0">
      <input id="j3" slot="s2" tabindex="2">
      <div id="j4" slot="s2" tabindex="3">
        <input id="j2" tabindex="1">
      </div>
      <template data-mode="open">
        <input id="k0" tabindex="0">
        <slot id="s2" name="s2"></slot>
        <input id="k1" tabindex="1">
      </template>
    </div>
    <input id="j6" tabindex="4">
    <input id="j5" tabindex="3">
  </template>
</div>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  function convertTemplatesToShadowRootsWithin(node) {
    const nodes = node.querySelectorAll('template');
    for (let i = 0; i < nodes.length; ++i) {
      const template = nodes[i];
      const parent = template.parentNode;
      parent.removeChild(template);
      const shadowRoot = parent.attachShadow({ mode: template.getAttribute('data-mode') || 'open' });
      shadowRoot.appendChild(document.importNode(template.content, true));
      convertTemplatesToShadowRootsWithin(shadowRoot);
    }
  }
  convertTemplatesToShadowRootsWithin(document.getElementById('x-foo'));
  function node(path) {
    let current = document;
    for (const part of path.split('/')) {
      current = (current.shadowRoot || current).getElementById(part);
    }
    return current;
  }
  function innermostActive(element = document.activeElement) {
    while (element && element.shadowRoot && element.shadowRoot.activeElement) {
      element = element.shadowRoot.activeElement;
    }
    return element;
  }
  function pressTab(shiftKey = false) {
    __moliDispatchTrustedKey('keydown', 'Tab', 'Tab', false, false, false, shiftKey);
  }
  const paths = [
    'i0',
    'x-foo/j5',
    'x-foo/x-bar',
    'x-foo/x-bar/k1',
    'x-foo/x-bar/k0',
    'x-foo/j1',
    'x-foo/j2',
    'x-foo/j3',
    'x-foo/j4',
    'i1',
    'i2',
    'x-foo/j0',
    'x-foo/j6'
  ];
  const seen = [];
  for (let i = 0; i + 1 < paths.length; i++) {
    node(paths[i]).focus();
    pressTab();
    seen.push(`${paths[i]}>${innermostActive() && innermostActive().id}`);
  }
  const reverse = [];
  for (let i = paths.length - 1; i > 0; i--) {
    node(paths[i]).focus();
    pressTab(true);
    reverse.push(`${paths[i]}<${innermostActive() && innermostActive().id}`);
  }
  return `${seen.join(',')}|${reverse.join(',')}`;
})()
"#,
        )
        .expect("Tab default action should navigate nested shadow scope pairwise");

    assert_eq!(
        result,
        "i0>j5,x-foo/j5>x-bar,x-foo/x-bar>k1,x-foo/x-bar/k1>k0,x-foo/x-bar/k0>j1,x-foo/j1>j2,x-foo/j2>j3,x-foo/j3>j4,x-foo/j4>i1,i1>i2,i2>j0,x-foo/j0>j6|x-foo/j6<j0,x-foo/j0<i2,i2<i1,i1<j4,x-foo/j4<j3,x-foo/j3<j2,x-foo/j2<j1,x-foo/j1<k0,x-foo/x-bar/k0<k1,x-foo/x-bar/k1<x-bar,x-foo/x-bar<j5,x-foo/j5<i0"
    );
}
#[test]
fn tab_key_handles_negative_shadow_focus_scopes() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-focus-negative-scope.test/",
        r#"<!doctype html>
<input id="i0" tabindex="0">
<div id="x-foo">
  <input id="i2" slot="s1" tabindex="2">
  <input id="i1" slot="s1" tabindex="1">
  <template data-mode="open">
    <div id="x-bar" tabindex="4">
      <input id="j1" slot="s2" tabindex="1">
      <slot id="s1" name="s1" slot="s2"></slot>
      <input id="j0" slot="s2" tabindex="0">
      <input id="j3" slot="s2" tabindex="2">
      <div id="j4" slot="s2" tabindex="3">
        <input id="j2" tabindex="1">
      </div>
      <template data-mode="open">
        <input id="k0" tabindex="0">
        <slot id="s2" name="s2" tabindex="-1"></slot>
        <input id="k1" tabindex="1">
      </template>
    </div>
    <div id="to-be-ignored-host" tabindex="-1">
      <template data-mode="open">
        <input id="ignored-input-in-shadow-host1" tabindex="1">
        <input id="ignored-input-in-shadow-host2" tabindex="2">
      </template>
    </div>
    <input id="j6" tabindex="4">
    <input id="j5" tabindex="3">
  </template>
</div>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  function convertTemplatesToShadowRootsWithin(node) {
    const nodes = node.querySelectorAll('template');
    for (let i = 0; i < nodes.length; ++i) {
      const template = nodes[i];
      const parent = template.parentNode;
      parent.removeChild(template);
      const shadowRoot = parent.attachShadow({ mode: template.getAttribute('data-mode') || 'open' });
      shadowRoot.appendChild(document.importNode(template.content, true));
      convertTemplatesToShadowRootsWithin(shadowRoot);
    }
  }
  convertTemplatesToShadowRootsWithin(document.getElementById('x-foo'));
  function node(path) {
    let current = document;
    for (const part of path.split('/')) {
      current = (current.shadowRoot || current).getElementById(part);
    }
    return current;
  }
  function innermostActive(element = document.activeElement) {
    while (element && element.shadowRoot && element.shadowRoot.activeElement) {
      element = element.shadowRoot.activeElement;
    }
    return element;
  }
  function pressTab(shiftKey = false) {
    __moliDispatchTrustedKey('keydown', 'Tab', 'Tab', false, false, false, shiftKey);
  }
  const first = [];
  const firstPaths = ['i0', 'x-foo/j5', 'x-foo/x-bar', 'x-foo/x-bar/k1', 'x-foo/x-bar/k0'];
  for (const path of firstPaths) {
    node(path).focus();
    pressTab();
    first.push(`${path}>${innermostActive() && innermostActive().id}`);
  }
  const second = [];
  const secondForward = [
    'x-foo/to-be-ignored-host/ignored-input-in-shadow-host1',
    'x-foo/to-be-ignored-host/ignored-input-in-shadow-host2'
  ];
  for (const path of secondForward) {
    node(path).focus();
    pressTab();
    second.push(`${path}>${innermostActive() && innermostActive().id}`);
  }
  const secondBackward = [
    'x-foo/to-be-ignored-host/ignored-input-in-shadow-host2',
    'x-foo/to-be-ignored-host/ignored-input-in-shadow-host1'
  ];
  for (const path of secondBackward) {
    node(path).focus();
    pressTab(true);
    second.push(`${path}<${innermostActive() && innermostActive().id}`);
  }
  return `${first.join(',')}|${second.join(',')}`;
})()
"#,
        )
        .expect("Tab default action should handle negative shadow focus scopes");

    assert_eq!(
        result,
        "i0>j5,x-foo/j5>x-bar,x-foo/x-bar>k1,x-foo/x-bar/k1>k0,x-foo/x-bar/k0>j6|x-foo/to-be-ignored-host/ignored-input-in-shadow-host1>ignored-input-in-shadow-host2,x-foo/to-be-ignored-host/ignored-input-in-shadow-host2>j6,x-foo/to-be-ignored-host/ignored-input-in-shadow-host2<ignored-input-in-shadow-host1,x-foo/to-be-ignored-host/ignored-input-in-shadow-host1<k0"
    );
}
#[test]
fn tab_key_skips_delegates_focus_host_but_uses_host_tabindex_scope() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-focus-delegates-scope.test/",
        r#"<!doctype html>
<div id="sandbox"></div>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  function pressTab(shiftKey = false) {
    __moliDispatchTrustedKey('keydown', 'Tab', 'Tab', false, false, false, shiftKey);
  }
  function innermostActive(element = document.activeElement) {
    while (element && element.shadowRoot && element.shadowRoot.activeElement) {
      element = element.shadowRoot.activeElement;
    }
    return element;
  }
  function setup(tabindex) {
    sandbox.innerHTML = `
      <input id="before">
      <div id="host"><input id="inner"></div>
      <input id="after">
    `;
    const host = document.getElementById('host');
    const inner = document.getElementById('inner');
    const root = host.attachShadow({ mode: 'open', delegatesFocus: true });
    root.appendChild(inner);
    if (tabindex !== null) {
      host.tabIndex = tabindex;
    }
    return { host, inner };
  }

  const zero = setup(0);
  document.getElementById('before').focus();
  pressTab();
  const zeroForward = `${document.activeElement.id}:${innermostActive().id}`;
  pressTab();
  const zeroAfter = innermostActive().id;
  pressTab(true);
  const zeroBackward = `${document.activeElement.id}:${innermostActive().id}`;

  const positive = setup(1);
  pressTab();
  const positiveFirst = `${document.activeElement.id}:${innermostActive().id}`;
  pressTab();
  const positiveNext = innermostActive().id;

  const negative = setup(-1);
  document.getElementById('before').focus();
  pressTab();
  const negativeSkip = innermostActive().id;

  return [
    zeroForward,
    zeroAfter,
    zeroBackward,
    positiveFirst,
    positiveNext,
    negativeSkip
  ].join('|');
})()
"#,
        )
        .expect("Tab default action should use delegatesFocus host as scope only");

    assert_eq!(
        result,
        "host:inner|after|host:inner|host:inner|before|after"
    );
}
#[test]
fn tab_key_keeps_shadow_host_focus_style_across_delegates_focus_siblings() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-focus-delegates-highlight.test/",
        r#"<!doctype html>
<section id="menus"></section>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  function pressTab(shiftKey = false) {
    __moliDispatchTrustedKey('keydown', 'Tab', 'Tab', false, false, false, shiftKey);
  }
  function addMenu(id, delegatesFocus) {
    const host = document.createElement('x-menu');
    host.id = id;
    host.tabIndex = 0;
    if (delegatesFocus) {
      host.setAttribute('delegatesFocus', '');
    }
    menus.appendChild(host);
    const root = host.attachShadow({ mode: 'open', delegatesFocus });
    const style = document.createElement('style');
    style.textContent = `
      :host { background-color: #aaa; }
      :host(:focus) { background-color: #ccc; }
      li { display: inline-block; background-color: #eee; }
      li:focus { background-color: #fff; }
    `;
    root.appendChild(style);
    for (let i = 0; i < 3; i++) {
      const item = document.createElement('li');
      item.tabIndex = 0;
      item.textContent = `${id}-${i}`;
      root.appendChild(item);
    }
    return host;
  }
  const ids = ['XMenu1', 'XMenu2', 'XMenu3', 'XMenu4'];
  const hosts = [
    addMenu('XMenu1', false),
    addMenu('XMenu2', true),
    addMenu('XMenu3', true),
    addMenu('XMenu4', true)
  ];
  function colors() {
    return ids.map(id => getComputedStyle(document.getElementById(id)).backgroundColor).join(',');
  }
  const seen = [];
  hosts[0].focus();
  for (let group = 0; group < 4; group++) {
    for (let i = 0; i < 3; i++) {
      pressTab();
    }
    seen.push(`${document.activeElement.id}:${colors()}`);
  }
  for (let group = 0; group < 3; group++) {
    for (let i = 0; i < 3; i++) {
      pressTab(true);
    }
    seen.push(`${document.activeElement.id}:${colors()}`);
  }
  return seen.join('|');
})()
"#,
        )
        .expect("delegatesFocus sibling host focus styles should follow tab navigation");

    assert_eq!(
        result,
        "XMenu1:rgb(204, 204, 204),rgb(170, 170, 170),rgb(170, 170, 170),rgb(170, 170, 170)|\
XMenu2:rgb(170, 170, 170),rgb(204, 204, 204),rgb(170, 170, 170),rgb(170, 170, 170)|\
XMenu3:rgb(170, 170, 170),rgb(170, 170, 170),rgb(204, 204, 204),rgb(170, 170, 170)|\
XMenu4:rgb(170, 170, 170),rgb(170, 170, 170),rgb(170, 170, 170),rgb(204, 204, 204)|\
XMenu3:rgb(170, 170, 170),rgb(170, 170, 170),rgb(204, 204, 204),rgb(170, 170, 170)|\
XMenu2:rgb(170, 170, 170),rgb(204, 204, 204),rgb(170, 170, 170),rgb(170, 170, 170)|\
XMenu1:rgb(204, 204, 204),rgb(170, 170, 170),rgb(170, 170, 170),rgb(170, 170, 170)"
    );
}
#[test]
fn command_for_element_popover_respects_reference_target_states() {
    let mut vm = new_streamed_parser_test_vm(
        "https://shadow-commandfor-popover.test/",
        r#"<!doctype html>
<button id="button" command="toggle-popover">Command</button>
<x-popover id="host" popover>
  <template shadowrootmode="open" shadowrootreferencetarget="popover">
    <div id="popover" popover></div>
  </template>
</x-popover>
"#,
    );

    let result = vm
        .eval(
            r#"
(() => {
  const button = document.getElementById('button');
  const host = document.getElementById('host');
  const popover = host.shadowRoot.getElementById('popover');
  button.commandForElement = host;
  const initialGetterIsHost = button.commandForElement === host;
  const initialReferenceTarget = host.shadowRoot.referenceTarget;

  let hostOpen = 0;
  let popoverOpen = 0;
  host.addEventListener('beforetoggle', (event) => {
    if (event.composedPath()[0] === host && event.newState === 'open') ++hostOpen;
  });
  popover.addEventListener('beforetoggle', (event) => {
    if (event.composedPath()[0] === popover && event.newState === 'open') ++popoverOpen;
  });

  button.click();
  popover.hidePopover();
  host.shadowRoot.referenceTarget = null;
  button.click();
  host.hidePopover();
  host.shadowRoot.referenceTarget = '';
  button.click();

  return `${initialGetterIsHost}|${initialReferenceTarget}|${button.commandForElement === host}|${host.shadowRoot.referenceTarget}|${popoverOpen}|${hostOpen}`;
})()
"#,
        )
        .expect("commandForElement popover should respect referenceTarget state");

    assert_eq!(result, "true|popover|false||1|1");
}

#[test]
fn highlight_registry_hits_shadow_and_light_dom_text_ranges() {
    let mut vm = new_storage_test_vm("https://highlight-registry-shadow.test/");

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
  const container = document.createElement('span');
  document.body.appendChild(container);
  container.setHTMLUnsafe(`
    <div id="host">
      <template shadowrootmode=open>
        <span>0123456789</span>
      </template>
    </div>`);
  const shadowRoot = container.querySelector('#host').shadowRoot;
  const spanInShadowDOM = shadowRoot.querySelector('span');
  let range = new Range();
  range.setStart(spanInShadowDOM.childNodes[0], 2);
  range.setEnd(spanInShadowDOM.childNodes[0], 10);
  const highlight = new Highlight(range);
  CSS.highlights.set('example-highlight', highlight);
  yield; // Publish this scene before reading its geometry.
const rect = spanInShadowDOM.getBoundingClientRect();
  const x = rect.left + 3 * (rect.width / spanInShadowDOM.textContent.length);
  const y = rect.top + rect.height / 2;
  const shadowResults = CSS.highlights.highlightsFromPoint(x, y, { shadowRoots: [shadowRoot] });
  const secondRange = new Range();
  secondRange.setStart(spanInShadowDOM.childNodes[0], 5);
  secondRange.setEnd(spanInShadowDOM.childNodes[0], 10);
  CSS.highlights.set('example-highlight-2', new Highlight(secondRange));

  container.setHTMLUnsafe(
    `0123456789<div id=host>
      <template shadowrootmode=open>
        <span>0123456789</span>
      </template>
    </div>0123456789`);
  const nestedShadowRoot = container.querySelector('#host').shadowRoot;
  const nestedSpan = nestedShadowRoot.querySelector('span');
  yield; // Publish this scene before reading its geometry.
const nestedRect = nestedSpan.getBoundingClientRect();
  const nestedCharacterWidth = nestedRect.width / nestedSpan.textContent.length;
  const nestedX = nestedRect.left + nestedCharacterWidth;
  const textPoint = (node) => {
    const textRange = new Range();
    textRange.selectNodeContents(node);
    const rect = textRange.getBoundingClientRect();
    return { x: rect.left + rect.width / node.data.length, y: rect.top + rect.height / 2 };
  };
  const firstPoint = textPoint(container.childNodes[0]);
  const thirdPoint = textPoint(container.childNodes[2]);
  range = new Range();
  range.setStart(container.childNodes[0], 0);
  range.setEnd(container.childNodes[2], 5);
  const lightHighlight = new Highlight(range);
  CSS.highlights.set('example-highlight', lightHighlight);
  const lightFirstResults = CSS.highlights.highlightsFromPoint(
    firstPoint.x,
    firstPoint.y
  );
  const lightShadowResults = CSS.highlights.highlightsFromPoint(
    nestedX,
    nestedRect.top + nestedRect.height / 2
  );
  const lightThirdResults = CSS.highlights.highlightsFromPoint(
    thirdPoint.x,
    thirdPoint.y
  );

  return JSON.stringify({
    shadowLength: shadowResults.length,
    shadowIdentity: shadowResults[0] && shadowResults[0].highlight === highlight,
    lightFirstLength: lightFirstResults.length,
    lightFirstIdentity: lightFirstResults[0] && lightFirstResults[0].highlight === lightHighlight,
    lightShadowLength: lightShadowResults.length,
    lightThirdLength: lightThirdResults.length,
    lightThirdIdentity: lightThirdResults[0] && lightThirdResults[0].highlight === lightHighlight
  });
})()
"#,
    )
    .expect("HighlightRegistry hit testing should evaluate");

    assert_eq!(
        result,
        r#"{"shadowLength":1,"shadowIdentity":true,"lightFirstLength":1,"lightFirstIdentity":true,"lightShadowLength":0,"lightThirdLength":1,"lightThirdIdentity":true}"#
    );
}

#[test]
fn highlight_registry_hits_cross_text_node_range_and_static_range() {
    let mut vm = new_storage_test_vm("https://highlight-registry-range-static-range.test/");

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
  CSS.highlights.clear();
  const span1 = document.createElement('span');
  span1.textContent = '0123456789';
  const span2 = document.createElement('span');
  span2.textContent = '0123456789';
  document.body.append(span1, document.createElement('br'), span2);
  const text1 = span1.firstChild;
  const text2 = span2.firstChild;

  const liveRange = new Range();
  liveRange.setStart(text1, 5);
  liveRange.setEnd(text1, 10);
  const staticRange = new StaticRange({
    startContainer: text1,
    startOffset: 2,
    endContainer: text2,
    endOffset: 8
  });
  const highlight = new Highlight(liveRange, staticRange);
  CSS.highlights.set('example-highlight', highlight);

  yield; // Publish this scene before reading its geometry.
const rect = span1.getBoundingClientRect();
  const characterWidth = rect.width / span1.textContent.length;
  const characterHeight = rect.height;
  const names = new Map([[liveRange, 'live'], [staticRange, 'static']]);
  const probe = (x, y) => {
    const results = CSS.highlights.highlightsFromPoint(x, y);
    if (results.length === 0) return '0';
    return results.length + ':' + results[0].ranges.map(range => names.get(range)).join(',');
  };

  return [
    probe(rect.left + 3 * characterWidth, rect.top + characterHeight / 2),
    probe(rect.left + 7 * characterWidth, rect.top + characterHeight / 2),
    probe(rect.left + characterWidth, rect.top + 1.5 * characterHeight),
    probe(rect.left + 9 * characterWidth, rect.top + 1.5 * characterHeight)
  ].join('|');
})()
"#,
    )
    .expect("HighlightRegistry Range/StaticRange hit testing should evaluate");

    assert_eq!(result, "1:static|1:live,static|1:static|0");
}

#[test]
fn highlight_setlike_add_and_registry_reset_preserve_order() {
    let mut vm = new_storage_test_vm("https://highlight-setlike.test/");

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
  CSS.highlights.clear();
  const span = document.createElement('span');
  span.textContent = '0123456789';
  document.body.appendChild(span);
  const range = new Range();
  range.setStart(span.childNodes[0], 0);
  range.setEnd(span.childNodes[0], 10);

  const setlike = new Highlight();
  const returned = setlike.add(range, range).add(range);

  const first = new Highlight(range);
  const replacement = new Highlight(range);
  const third = new Highlight(range);
  const fourth = new Highlight(range);
  CSS.highlights.set('first', first);
  CSS.highlights.set('replace-me', new Highlight(range));
  CSS.highlights.set('third', third);
  CSS.highlights.set('fourth', fourth);
  CSS.highlights.set('replace-me', replacement);

  yield; // Publish this scene before reading its geometry.
const rect = span.getBoundingClientRect();
  const names = new Map([
    [first, 'first'],
    [replacement, 'replacement'],
    [third, 'third'],
    [fourth, 'fourth']
  ]);
  const order = CSS.highlights
    .highlightsFromPoint(rect.left + 1, rect.top + rect.height / 2)
    .map(entry => names.get(entry.highlight))
    .join(',');

  return JSON.stringify({
    size: setlike.size,
    returned: returned === setlike,
    has: setlike.has(range),
    order
  });
})()
"#,
    )
    .expect("Highlight setlike and registry order probe should evaluate");

    assert_eq!(
        result,
        r#"{"size":1,"returned":true,"has":true,"order":"fourth,third,replacement,first"}"#
    );
}
