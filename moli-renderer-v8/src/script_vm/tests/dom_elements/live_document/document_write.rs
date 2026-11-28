use super::*;

#[tokio::test]
async fn document_open_keeps_already_queued_window_timer_task() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm =
        new_storage_test_vm_with_loader("https://document-open-keeps-window-task.test/", &loader);

    assert_eq!(
        vm.eval(
            r#"
            (() => {
              globalThis.__documentOpenTaskLog = [];
              setTimeout(() => {
                __documentOpenTaskLog.push(document.getElementById('replacement')?.textContent);
              }, 0);
              document.open();
              document.write('<main id=replacement>new document</main>');
              document.close();
              return __documentOpenTaskLog.length;
            })()
            "#,
        )
        .expect("document.open queued timer setup should evaluate"),
        "0"
    );

    for _ in 0..4 {
        let _ = vm
            .run_next_due_timer_callback_for_test(&loader)
            .await
            .expect("the exact timer body should advance the pre-open Window timer");
        if vm
            .eval("__documentOpenTaskLog.length")
            .expect("document.open task count should evaluate")
            == "1"
        {
            break;
        }
    }

    assert_eq!(
        vm.eval("__documentOpenTaskLog.join('|')")
            .expect("document.open task result should evaluate"),
        "new document"
    );
}

#[test]
fn document_visibility_and_default_view_follow_receiver_across_realms() {
    let mut vm = new_storage_test_vm("https://document-visibility-realms.test/");

    vm.eval(
        r#"
(() => {
  const frame = document.createElement("iframe");
  frame.id = "visibility-live-frame";
  (document.body || document.documentElement || document).appendChild(frame);
})()
"#,
    )
    .expect("visibility child frame should be created");
    materialize_single_child_default_realm_for_test(
        &mut vm,
        "document visibility and defaultView child Realm",
    );

    let result = vm
        .eval(
            r#"
(() => {
  const errors = [];
  const check = (condition, message) => { if (!condition) errors.push(message); };
  const childWindow = document.getElementById("visibility-live-frame").contentWindow;
  const child = childWindow.document;
  const parentView = Object.getOwnPropertyDescriptor(Document.prototype, "defaultView").get;
  const childView = Object.getOwnPropertyDescriptor(childWindow.Document.prototype, "defaultView").get;
  const parentHidden = Object.getOwnPropertyDescriptor(Document.prototype, "hidden").get;
  const childHidden = Object.getOwnPropertyDescriptor(childWindow.Document.prototype, "hidden").get;
  const parentVisibility = Object.getOwnPropertyDescriptor(Document.prototype, "visibilityState").get;
  const childVisibility = Object.getOwnPropertyDescriptor(childWindow.Document.prototype, "visibilityState").get;
  check(parentView.call(document) === window, "parent defaultView");
  check(parentView.call(child) === childWindow, "parent getter on child defaultView");
  check(childView.call(document) === window, "child getter on parent defaultView");
  check(childView.call(child) === childWindow, "child defaultView");
  check(!parentHidden.call(child) && parentVisibility.call(child) === "visible", "child is visible through parent getters");
  check(!childHidden.call(document) && childVisibility.call(document) === "visible", "parent is visible through child getters");
  const windowless = child.implementation.createHTMLDocument("");
  check(childView.call(windowless) === null, "windowless defaultView through child getter");
  check(parentHidden.call(windowless) && parentVisibility.call(windowless) === "hidden", "windowless remains hidden through parent getters");
  const popup = window.open("about:blank", "visibility-popup");
  check(popup !== null, "popup created");
  try {
    check(!popup.document.hidden && popup.document.visibilityState === "visible", "live popup is visible");
    check(parentView.call(popup.document) === popup, "popup defaultView through parent getter");
  } finally {
    popup.close();
  }
  return JSON.stringify(errors);
})()
"#,
        )
        .expect("cross-realm document visibility and view probe should evaluate");

    assert_eq!(result, "[]");
}

#[test]
fn child_document_open_initializes_native_no_quirks_mode() {
    for open in ["d.open()", "d.write('<!doctype html')"] {
        let mut vm = new_parsed_test_vm(
            "https://child-document-open-native-mode.test/",
            "<body>quirks parent",
        );
        vm.eval(&format!(
            r#"
const f = document.body.appendChild(document.createElement('iframe'));
f.id = 'mode-frame';
const d = f.contentDocument;
{open};
const html = d.appendChild(d.createElement('html'));
html.appendChild(d.createElement('body'));
d.body.innerHTML = '<p class="UPPER">child</p>';
"#
        ))
        .unwrap();
        assert_eq!(
            vm.eval("JSON.stringify([d.compatMode, d.querySelectorAll('.upper').length, document.compatMode])")
                .unwrap(),
            r#"["CSS1Compat",0,"BackCompat"]"#,
            "{open}"
        );
        let host = vm._context_host.borrow();
        let frame = host.dom_host().element_handle_by_id("mode-frame").unwrap();
        let document = host.child_browsing_context_document_handle(frame).unwrap();
        assert_eq!(
            host.dom_host()
                .node(document)
                .unwrap()
                .as_document()
                .unwrap()
                .quirks_mode(),
            selectors::matching::QuirksMode::NoQuirks,
            "{open}: native mode must not be limited-quirks"
        );
    }
}
