use super::*;

#[test]
fn iframe_dimension_attributes_follow_the_cascade_and_update_layout() {
    let mut vm = new_parsed_test_vm(
        "https://iframe-dimensions.test/",
        r#"<!doctype html>
        <iframe id="frame" width="360" height="454" style="border: 0"></iframe>
        <iframe id="overridden" height="500" style="height: 80px; border: 0"></iframe>"#,
    );
    vm.set_layout_policy(moli_page_types::LayoutPolicy::Realtime);

    let result = vm
        .eval(
            r#"
(() => {
  const frame = document.getElementById('frame');
  const size = element => [element.offsetWidth, element.offsetHeight];
  const values = [size(frame), document.getElementById('overridden').offsetHeight];
  frame.setAttribute('height', '260');
  values.push(size(frame));
  frame.removeAttribute('height');
  values.push(size(frame));
  return JSON.stringify(values);
})()
"#,
        )
        .expect("iframe dimension hints should update layout");

    assert_eq!(result, "[[360,454],80,[360,260],[360,150]]");
}

#[test]
fn mouse_event_offsets_follow_retargeted_shadow_targets() {
    let mut vm = new_rendered_test_vm(
        "https://shadow-mouse-offset.test/",
        r#"<html><head></head><body></body></html>"#,
    );

    let result = eval_with_layout_publications(&mut vm,
            r#"
(function* () {
  const pageStyle = document.createElement('style');
  pageStyle.textContent =
    'html, body { padding: 0; margin: 0; } ' +
    'my-host { display: block; width: 180px; height: 80px; margin: 10px 20px; padding: 10px; }';
  document.documentElement.firstChild.appendChild(pageStyle);
  // Keep the span non-atomic while fixing the shared line-box top used by
  // MouseEvent offsets. The span's own fragment top still depends on font
  // metrics, so compare it only across equivalent light/shadow trees below.
  const shadowStyle =
    '#container { width: 160px; height: 60px; padding: 10px; } ' +
    '#target { line-height: 20px; vertical-align: top; margin-left: 5px; }';

  function makeHost(id) {
    for (const host of document.querySelectorAll('my-host')) {
      host.remove();
    }
    const host = document.createElement('my-host');
    host.id = id;
    document.body.appendChild(host);
    return host;
  }

  function attachLoggers(targets, eventType) {
    const logs = [];
    for (const target of targets) {
      target.addEventListener(eventType, function (event) {
        logs.push([
          this.localName || '#shadow-root',
          event.target.localName,
          event.offsetX,
          event.offsetY
        ].join(':'));
      });
    }
    return logs;
  }

  const light = makeHost('light');
  light.innerHTML =
    '<style>' + shadowStyle + '</style><div id="container"><span id="target">Click</span></div>';
  const lightTarget = light.querySelector('#target');
yield; // Publish this scene before reading its geometry.
  const lightTargetOffsetTop = lightTarget.offsetTop;
  const lightContainer = light.querySelector('#container');
  const lightLogs = attachLoggers([lightTarget, lightContainer, light, document.body], 'light-down');
  const lightEvent = new MouseEvent('light-down', {
    clientX: 51.4,
    clientY: 37.4,
    composed: true,
    bubbles: true
  });
  lightTarget.dispatchEvent(lightEvent);
  const offsetDescriptor =
    Object.getOwnPropertyDescriptor(MouseEvent.prototype, 'offsetX');
  let incompatibleReceiver;
  try {
    offsetDescriptor.get.call({});
    incompatibleReceiver = 'accepted';
  } catch (error) {
    incompatibleReceiver = error.name;
  }
  const lightResult = [
    light.offsetLeft,
    light.offsetTop,
    lightTarget.offsetLeft,
    Object.hasOwn(lightEvent, 'offsetX'),
    Object.hasOwn(lightEvent, 'offsetY'),
    Object.hasOwn(MouseEvent.prototype, 'offsetX'),
    Object.hasOwn(MouseEvent.prototype, 'offsetY'),
    offsetDescriptor.get.name,
    offsetDescriptor.get.length,
    offsetDescriptor.enumerable,
    offsetDescriptor.configurable,
    offsetDescriptor.get.call(lightEvent) === lightEvent.offsetX,
    incompatibleReceiver,
    lightLogs.join(',')
  ].join('|');

  const closed = makeHost('closed');
  const root = closed.attachShadow({ mode: 'closed' });
  root.innerHTML =
    '<style>' + shadowStyle + '</style><div id="container"><span id="target">Click</span></div>';
  const closedTarget = root.querySelector('#target');
  const closedContainer = root.querySelector('#container');
yield; // Publish this scene before reading its geometry.
  const closedLogs = attachLoggers([closedTarget, closedContainer, root, closed, document.body], 'closed-down');
  closedTarget.dispatchEvent(new MouseEvent('closed-down', {
    clientX: 51.4,
    clientY: 37.4,
    composed: true,
    bubbles: true
  }));
  const closedResult = [
    closedTarget.offsetLeft,
    closedTarget.offsetTop === lightTargetOffsetTop,
    closedLogs.join(',')
  ].join('|');

  const slotted = makeHost('slotted');
  const slottedRoot = slotted.attachShadow({ mode: 'open' });
  slottedRoot.innerHTML =
    '<style>' + shadowStyle + '</style><div id="container"><slot></slot></div>';
  slotted.innerHTML =
    '<style>' + shadowStyle + '</style><div id="target">Click</div>';
  const slottedTarget = slotted.querySelector('#target');
  const slottedContainer = slottedRoot.querySelector('#container');
  yield; // Publish the slotted scene before dispatching geometry-dependent events.
  const slottedLogs = attachLoggers([
    slottedTarget,
    slottedContainer,
    slottedRoot,
    slotted,
    document.body
  ], 'slotted-down');
  slottedTarget.dispatchEvent(new MouseEvent('slotted-down', {
    clientX: 51.4,
    clientY: 37.4,
    composed: true,
    bubbles: true
  }));
  const slottedResult = [
    slottedTarget.offsetLeft,
    slottedTarget.offsetTop,
    slottedLogs.join(',')
  ].join('|');

  return [lightResult, closedResult, slottedResult].join('|');
})()
"#,
        )
        .expect("MouseEvent offsetX/Y should evaluate across shadow boundaries");

    assert_eq!(
        result,
        concat!(
            "20|10|45|false|false|true|true|get offsetX|0|true|true|true|TypeError|",
            "span:span:21:17,div:span:21:17,my-host:span:21:17,body:span:21:17|",
            "45|true|",
            "span:span:21:17,div:span:21:17,#shadow-root:span:21:17,",
            "my-host:my-host:31:27,body:my-host:31:27|",
            "45|30|",
            "div:div:6:7,div:div:6:7,#shadow-root:div:6:7,",
            "my-host:div:6:7,body:div:6:7"
        )
    );
}

#[test]
fn custom_function_provenance_probe_preserves_the_retained_style_world() {
    let mut vm = new_parsed_test_vm(
        "https://custom-function-retained-world.test/",
        r#"<!doctype html><style>
          @function --answer() { result: 42px; }
          #target { color: rgb(1, 2, 3); --resolved: --answer(); }
        </style><div id=target></div>"#,
    );
    assert_eq!(
        vm.eval("getComputedStyle(document.getElementById('target')).color")
            .expect("ordinary style should establish the retained world"),
        "rgb(1, 2, 3)"
    );
    let document = vm.document_handle_for_test();
    let stylist_identity = vm.retained_stylist_identity_for_document_for_test(document);
    let rebuilds = vm.retained_style_system_rebuild_count_for_document_for_test(document);
    let updates = vm.retained_style_system_update_count_for_document_for_test(document);

    assert_eq!(
        vm.eval(
            "getComputedStyle(document.getElementById('target')).getPropertyValue('--resolved')",
        )
        .expect("custom function should resolve through the isolated provenance probe"),
        "42px"
    );
    assert_eq!(
        vm.retained_stylist_identity_for_document_for_test(document),
        stylist_identity,
        "a compatibility probe must not replace the Document Stylist"
    );
    assert_eq!(
        vm.retained_style_system_rebuild_count_for_document_for_test(document),
        rebuilds,
        "a compatibility probe must not rebuild the retained style world"
    );
    assert_eq!(
        vm.retained_style_system_update_count_for_document_for_test(document),
        updates,
        "a compatibility probe must not flush the retained style world"
    );
    assert_eq!(
        vm.eval("getComputedStyle(document.getElementById('target')).color")
            .expect("the retained world should remain readable after the probe"),
        "rgb(1, 2, 3)"
    );
}

#[test]
fn raw_custom_function_scanner_respects_owner_media_changes() {
    let mut vm = new_parsed_test_vm(
        "https://custom-function-owner-media.test/",
        r#"<!doctype html>
        <style>#target { --actual: --print-only(); }</style>
        <style media="print">
          @function --print-only() { result: 42px; }
        </style>
        <div id="target"></div>"#,
    );

    assert_eq!(
        vm.eval(
            "getComputedStyle(document.getElementById('target')).getPropertyValue('--actual')",
        )
        .expect("screen custom property should evaluate"),
        "--print-only()",
        "a function in a print-only source must not resolve in screen media",
    );

    vm.set_emulated_media(&crate::protocol_types::EmulatedMediaOverrides {
        media: Some("print".to_owned()),
        ..Default::default()
    });
    assert_eq!(
        vm.eval(
            "getComputedStyle(document.getElementById('target')).getPropertyValue('--actual')",
        )
        .expect("print custom property should evaluate"),
        "42px",
        "the function must become visible when its owner media becomes effective",
    );

    vm.set_emulated_media(&crate::protocol_types::EmulatedMediaOverrides::default());
    assert_eq!(
        vm.eval(
            "getComputedStyle(document.getElementById('target')).getPropertyValue('--actual')",
        )
        .expect("restored screen custom property should evaluate"),
        "--print-only()",
        "leaving print must hide the raw custom function source again",
    );
}

#[test]
fn raw_custom_function_scanner_filters_shadow_owner_media() {
    let mut vm = new_parsed_test_vm(
        "https://shadow-custom-function-owner-media.test/",
        "<!doctype html><body></body>",
    );
    vm.eval(
        r#"(() => {
          const host = document.createElement('section');
          document.body.append(host);
          const shadow = host.attachShadow({ mode: 'open' });
          shadow.innerHTML = `
            <style>#target { --actual: --shadow-print-only(); }</style>
            <style media="print">
              @function --shadow-print-only() { result: 23px; }
            </style>
            <span id="target"></span>`;
          globalThis.__shadowFunctionTarget = shadow.getElementById('target');
        })()"#,
    )
    .expect("shadow custom function fixture should initialize");
    let probe = "getComputedStyle(__shadowFunctionTarget).getPropertyValue('--actual')";

    assert_eq!(
        vm.eval(probe).expect("screen shadow function state"),
        "--shadow-print-only()",
    );
    vm.set_emulated_media(&crate::protocol_types::EmulatedMediaOverrides {
        media: Some("print".to_owned()),
        ..Default::default()
    });
    assert_eq!(
        vm.eval(probe).expect("print shadow function state"),
        "23px",
        "a shadow-scoped function must become visible only in its effective owner media",
    );
    vm.set_emulated_media(&crate::protocol_types::EmulatedMediaOverrides::default());
    assert_eq!(
        vm.eval(probe).expect("restored shadow function state"),
        "--shadow-print-only()",
    );
}
