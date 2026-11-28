use super::*;

#[test]
fn svg_create_rect_supports_capability_detection_and_detached_float_values() {
    let mut vm = new_storage_test_vm("https://svg-rect.test/");
    assert_eq!(
        vm.eval(include_str!(
            "../../../../../../tests/fixtures/svg-create-rect.js"
        ))
        .expect("SVGRect contract should pass"),
        "svg-create-rect:ok"
    );
}

#[test]
fn vertical_block_flow_uses_writing_mode_instead_of_inline_direction_for_x_anchor() {
    let mut vm = new_storage_test_vm("https://vertical-block-flow-anchor.test/");
    vm.eval(
        r#"
        (() => {
          if (!document.documentElement) {
            document.appendChild(document.createElement("html"));
          }
          if (!document.body) {
            document.documentElement.appendChild(document.createElement("body"));
          }
          document.documentElement.style.margin = "0";
          document.body.style.margin = "0";
          document.body.innerHTML = `
            <style>
              .case {
                width: 200px;
                height: 200px;
                margin: 1px;
                padding: 0;
                border: 0;
                overflow: auto;
                scrollbar-gutter: stable;
              }
              .case > div { width: 300px; height: 300px; }
              .vlr { writing-mode: vertical-lr; }
              .vrl { writing-mode: vertical-rl; }
              .thin { scrollbar-width: thin; }
              .none { scrollbar-width: none; }
              .rtl { direction: rtl; }
              .boxed {
                box-sizing: border-box;
                width: 240px;
                border-style: solid;
                border-width: 0 4px 0 3px;
                padding: 0 7px 0 11px;
                scrollbar-width: none;
              }
              .boxed > div {
                margin-left: 13px;
                margin-right: 17px;
                position: relative;
                left: 5px;
              }
            </style>
            <div id="vlr-auto" class="case vlr"><div></div></div>
            <div id="vlr-thin" class="case vlr thin"><div></div></div>
            <div id="vlr-none" class="case vlr none"><div></div></div>
            <div id="vrl-auto" class="case vrl"><div></div></div>
            <div id="vrl-thin" class="case vrl thin"><div></div></div>
            <div id="vrl-none" class="case vrl none"><div></div></div>
            <div id="vlr-rtl" class="case vlr rtl"><div></div></div>
            <div id="vrl-rtl" class="case vrl rtl"><div></div></div>
            <div id="boxed-vlr" class="case boxed vlr rtl"><div></div></div>
            <div id="boxed-vrl" class="case boxed vrl"><div></div></div>`;
        })()
        "#,
    )
    .expect("vertical block-flow fixture should initialize");
    publish_layout_for_test(&mut vm);

    assert_eq!(
        vm.eval(
            r#"
            JSON.stringify([
              "vlr-auto", "vlr-thin", "vlr-none",
              "vrl-auto", "vrl-thin", "vrl-none",
              "vlr-rtl", "vrl-rtl", "boxed-vlr", "boxed-vrl"
            ].map(id => {
              const container = document.getElementById(id);
              const content = container.firstElementChild;
              return [
                container.offsetWidth,
                container.clientWidth,
                container.offsetLeft,
                content.offsetLeft,
                content.offsetWidth,
              ];
            }))
            "#,
        )
        .expect("vertical block-flow metrics should evaluate"),
        "[[200,185,1,1,300],[200,190,1,1,300],[200,200,1,1,300],[200,185,1,-114,300],[200,190,1,-109,300],[200,200,1,-99,300],[200,185,1,1,300],[200,185,1,-114,300],[240,233,1,33,300],[240,233,1,-82,300]]"
    );
}

#[test]
fn exec_command_select_all_targets_editing_host_and_skips_inert_text() {
    let mut vm = new_storage_test_vm("https://exec-command-select-all-selection.test/");

    vm.eval(
        r##"
(() => {
  const html = document.documentElement || document.appendChild(document.createElement("html"));
  const body = document.body || html.appendChild(document.createElement("body"));
  const root = document.createElement("section");
  root.id = "selection-root";
  body.appendChild(root);
  root.innerHTML = '<div inert>hidden inert</div><div>visible text</div>';
  return 'installed';
})()
"##,
    )
    .expect("document selectAll fixture should initialize");
    publish_layout_for_test(&mut vm);
    let document_result = vm
        .eval(
            r##"
(() => {
  const body = document.body;
  const selection = getSelection();
  body.focus();
  const documentReturned = document.execCommand("selectAll");
  const documentText = selection.toString().trim();
  const documentRange = selection.getRangeAt(0);
  const documentRangeSpansBody =
    documentRange.startContainer === body &&
    documentRange.startOffset === 0 &&
    documentRange.endContainer === body &&
    documentRange.endOffset === body.childNodes.length;
  selection.removeAllRanges();
  return JSON.stringify({ documentReturned, documentText, documentRangeSpansBody });
})()
"##,
        )
        .expect("document selectAll selection probe should evaluate");
    assert_eq!(
        document_result,
        r#"{"documentReturned":true,"documentText":"visible text","documentRangeSpansBody":true}"#
    );

    vm.eval(
        r##"
(() => {
  const root = document.getElementById("selection-root");
  root.innerHTML =
    '<p>preceding text</p><div id="host" contenteditable>editable text</div><p>following text</p>';
  return 'installed';
})()
"##,
    )
    .expect("editing-host selectAll fixture should initialize");
    publish_layout_for_test(&mut vm);
    let host_result = vm
        .eval(
            r##"
(() => {
  const root = document.getElementById("selection-root");
  const selection = getSelection();
  const host = root.querySelector("#host");
  host.focus();
  const hostReturned = document.execCommand("selectAll");
  const hostText = selection.toString();
  const hostRange = selection.getRangeAt(0);

  return JSON.stringify({
    hostReturned,
    hostHasEditableText: hostText.includes("editable text"),
    hostHasPrecedingText: hostText.includes("preceding text"),
    hostHasFollowingText: hostText.includes("following text"),
    hostRangeSpansHost:
      hostRange.startContainer === host &&
      hostRange.startOffset === 0 &&
      hostRange.endContainer === host &&
      hostRange.endOffset === host.childNodes.length
  });
})()
"##,
        )
        .expect("execCommand selectAll selection probe should evaluate");

    assert_eq!(
        host_result,
        r#"{"hostReturned":true,"hostHasEditableText":true,"hostHasPrecedingText":false,"hostHasFollowingText":false,"hostRangeSpansHost":true}"#
    );
}
#[test]
fn exec_command_select_all_respects_modal_dialog_inertness() {
    let mut vm = new_storage_test_vm("https://exec-command-select-all-modal-dialog.test/");

    let result = eval_with_layout_publications(
        &mut vm,
        r##"
(function* () {
  const html = document.documentElement || document.appendChild(document.createElement("html"));
  const body = document.body || html.appendChild(document.createElement("body"));
  body.textContent = "";
  body.append(
    document.createTextNode("Here is a text node you can't select while the dialog is open."),
    document.createElement("div"),
    document.createTextNode("Trailing text.")
  );
  const wrapper = body.querySelector("div");
  const dialog = document.createElement("dialog");
  wrapper.appendChild(dialog);
  dialog.textContent = "I'm selectable.";
  const selection = getSelection();

  dialog.showModal();
yield; // Publish this scene before reading its geometry.
  selection.selectAllChildren(body);
  const manualBodyText = selection.toString();
  selection.removeAllRanges();

  const commandReturned = document.execCommand("selectAll");
  const commandText = selection.toString();
  const commandRange = selection.getRangeAt(0);
  const commandRangeSpansDialog =
    commandRange.startContainer === dialog &&
    commandRange.startOffset === 0 &&
    commandRange.endContainer === dialog &&
    commandRange.endOffset === dialog.childNodes.length;

  wrapper.inert = true;
  selection.selectAllChildren(body);
  const inertAncestorText = selection.toString();
  wrapper.inert = false;

  dialog.close();
  selection.selectAllChildren(body);
yield; // Publish this scene before reading its geometry.
  const afterCloseText = selection.toString();

  return JSON.stringify({
    manualBodyText,
    commandReturned,
    commandText,
    commandRangeSpansDialog,
    inertAncestorText,
    afterCloseHasOutside: afterCloseText.includes("text node you can't select"),
    afterCloseHasDialog: afterCloseText.includes("I'm selectable."),
    afterCloseHasTrailing: afterCloseText.includes("Trailing text.")
  });
})()
"##,
    )
    .expect("execCommand selectAll modal dialog inertness probe should evaluate");

    assert_eq!(
        result,
        r#"{"manualBodyText":"I'm selectable.","commandReturned":true,"commandText":"I'm selectable.","commandRangeSpansDialog":true,"inertAncestorText":"I'm selectable.","afterCloseHasOutside":true,"afterCloseHasDialog":false,"afterCloseHasTrailing":true}"#
    );
}
#[test]
fn input_button_offset_width_reflects_label_value() {
    let mut vm = new_storage_test_vm("https://forms-input-button-width.test/");

    vm.eval(r#"
              const empty = document.createElement('input');
              empty.type = 'button';
              const labelled = document.createElement('input');
              labelled.type = 'button';
              labelled.value = 'BUTTON';
              const html = document.documentElement || document.appendChild(document.createElement('html'));
              const body = document.body || html.appendChild(document.createElement('body'));
              body.append(empty, labelled);
"#).expect("prepare button label geometry");
    publish_layout_for_test(&mut vm);
    let result = vm
        .eval(
            r#"(() => {              return [
                empty.value,
                labelled.value,
                empty.offsetWidth,
                labelled.offsetWidth,
                labelled.offsetWidth > empty.offsetWidth
              ].join('|');
            })()"#,
        )
        .expect("button input intrinsic width should reflect its label");

    let fields = result.split('|').collect::<Vec<_>>();
    assert_eq!(fields.len(), 5);
    assert_eq!(fields[0], "");
    assert_eq!(fields[1], "BUTTON");
    let empty_width = fields[2]
        .parse::<u32>()
        .expect("empty button width should be numeric");
    let labelled_width = fields[3]
        .parse::<u32>()
        .expect("labelled button width should be numeric");
    assert!(empty_width > 0);
    assert!(labelled_width > empty_width);
    assert_eq!(fields[4], "true");
}

#[test]
fn response_csp_sandbox_disables_top_document_scripting_semantics() {
    let mut vm = new_storage_html_test_vm("https://response-sandbox-noscript.test/");
    vm.set_response_content_security_policies(&["sandbox".to_owned()]);

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.body || document.documentElement || document;
  const inner = document.createElement("div");
  inner.innerHTML = "<noscript><span id=inner-fallback></span></noscript>";
  root.appendChild(inner);

  globalThis.__sandboxDynamicScriptRan = false;
  const script = document.createElement("script");
  script.textContent = "globalThis.__sandboxDynamicScriptRan = true";
  root.appendChild(script);

  globalThis.__sandboxHandlerRan = false;
  const button = document.createElement("button");
  button.setAttribute("onclick", "globalThis.__sandboxHandlerRan = true");
  root.appendChild(button);
  button.click();

  const beforeOpen = [
    document.getElementById("inner-fallback") !== null,
    globalThis.__sandboxDynamicScriptRan,
    globalThis.__sandboxHandlerRan
  ];

  document.open();
  document.write(
    "<!doctype html><noscript><main id=document-write-fallback></main></noscript>"
  );
  document.close();
  return beforeOpen.concat(
    document.getElementById("document-write-fallback") !== null
  ).join("|");
})()
"#,
        )
        .expect("response CSP sandbox scripting probe should evaluate");

    assert_eq!(result, "true|false|false|true");
}
#[tokio::test(flavor = "current_thread")]
async fn one_sided_document_domain_disables_original_tuple_origin_fast_path() {
    const HOST: &str = "www.example.test";

    let server = StaticHttpServer::spawn(2).await;
    let parent_url = server.url_for_host(HOST, "/page.html");
    let child_url = server.url_for_host(HOST, "/child.html");
    let loader = static_http_loader([server.resolve_entry(HOST)]);
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(parent_url.as_str(), &loader);
    vm.eval(&format!(
        "globalThis.__oneSidedDomainChildUrl = {};",
        serde_json::to_string(child_url.as_str()).expect("serialize document.domain child URL")
    ))
    .expect("document.domain child URL should install");

    vm.exec(
        r#"
const frame = document.createElement("iframe");
globalThis.__oneSidedDomainChildLoaded = false;
frame.onload = () => { globalThis.__oneSidedDomainChildLoaded = true; };
frame.src = globalThis.__oneSidedDomainChildUrl;
(document.body || document.documentElement || document).appendChild(frame);
globalThis.__oneSidedDomainFrame = frame;
globalThis.__probeOneSidedDomainFrame = () => {
  try {
    return frame.contentWindow.document.domain;
  } catch (error) {
    return error && error.name;
  }
};
"#,
        None,
    )
    .expect("same-origin document.domain frame setup should run");
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(globalThis.__oneSidedDomainChildLoaded)",
        "true",
        "same-origin document.domain child should load",
    )
    .await;

    let child_context_id = vm
        .live_child_default_runtime_realm_inventory()
        .into_iter()
        .map(|realm| realm.context_id)
        .next()
        .expect("same-origin child realm should materialize");
    assert_eq!(
        vm.eval("__probeOneSidedDomainFrame()")
            .expect("initial same-origin access probe should evaluate"),
        "www.example.test"
    );
    assert_eq!(
        vm.eval("document.domain = document.domain; __probeOneSidedDomainFrame()")
            .expect("one-sided exact-domain access probe should evaluate"),
        "SecurityError"
    );
    assert_eq!(
        vm.eval_in_child_default_context(
            child_context_id,
            r#"
(() => {
  const before = (() => {
    try {
      return parent.document.domain;
    } catch (error) {
      return error && error.name;
    }
  })();
  document.domain = document.domain;
  return [before, parent.document.domain].join("|");
})()
"#,
        )
        .expect("two-sided exact-domain access probe should evaluate"),
        "SecurityError|www.example.test"
    );
    assert_eq!(
        vm.eval("__probeOneSidedDomainFrame()")
            .expect("restored exact-domain access probe should evaluate"),
        "www.example.test"
    );

    vm.exec(
        r#"
const retiredFrame = document.createElement("iframe");
globalThis.__retiredOneSidedDomainChildLoaded = false;
retiredFrame.onload = () => { globalThis.__retiredOneSidedDomainChildLoaded = true; };
retiredFrame.src = globalThis.__oneSidedDomainChildUrl;
(document.body || document.documentElement || document).appendChild(retiredFrame);
globalThis.__retiredOneSidedDomainWindow = retiredFrame.contentWindow;
"#,
        None,
    )
    .expect("one-sided document.domain retired Window setup should run");
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(globalThis.__retiredOneSidedDomainChildLoaded)",
        "true",
        "fresh child without document.domain should load",
    )
    .await;

    assert_eq!(
        vm.eval(
            r#"
(() => {
  const probe = () => {
    try {
      return __retiredOneSidedDomainWindow.document.domain;
    } catch (error) {
      return error && error.name;
    }
  };
  const beforeRemoval = probe();
  document.querySelectorAll("iframe")[1].remove();
  return [beforeRemoval, probe()].join("|");
})()
"#,
        )
        .expect("retired one-sided document.domain Window probe should evaluate"),
        "SecurityError|SecurityError"
    );
    assert_eq!(
        server.finish_targets().await,
        vec!["/child.html", "/child.html"]
    );
}

#[test]
fn location_reload_replaces_initial_empty_iframe_document_and_dispatches_load() {
    let mut vm = new_storage_test_vm("https://initial-empty-reload.test/page.html");

    vm.exec(
        r#"
const frame = document.createElement('iframe');
(document.body || document.documentElement || document).appendChild(frame);
globalThis.__initialReloadFrame = frame;
globalThis.__initialReloadDocument = frame.contentDocument;
globalThis.__initialReloadLoads = 0;
frame.onload = () => ++__initialReloadLoads;
frame.contentWindow.location.reload();
"#,
        None,
    )
    .expect("initial-empty iframe reload should evaluate");
    assert!(
        vm.has_pending_child_navigation_commit_for_test(),
        "reloading an ordinary initial about:blank iframe must queue a navigation"
    );

    vm.drain_pending_child_frame_work_for_test();
    assert_eq!(
        vm.eval(
            r#"[
  __initialReloadFrame.contentDocument !== __initialReloadDocument,
  __initialReloadLoads,
  __initialReloadFrame.contentWindow.location.href
].join('|')"#,
        )
        .expect("initial-empty iframe reload result should evaluate"),
        "true|1|about:blank"
    );
}
