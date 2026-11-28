use super::*;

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
