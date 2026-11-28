use super::*;

#[test]
fn domcontentloaded_listener_watchdog_terminates_runaway_listener_and_recovers_isolate() {
    let _watchdog_timeout =
        crate::v8_execution_watchdog::V8ExecutionWatchdog::override_timeout_for_test(
            crate::v8_execution_watchdog::V8ExecutionWatchdogKind::LifecycleEvent,
            std::time::Duration::from_millis(500),
        );
    let mut vm = new_storage_test_vm("https://example.com/");

    vm.exec(
        r#"
        document.addEventListener("DOMContentLoaded", () => {
            while (true) {}
        });
        "#,
        None,
    )
    .expect("listener registration should succeed");

    let error = vm
        .dispatch_document_lifecycle_event("DOMContentLoaded")
        .expect_err("runaway DOMContentLoaded listener should be terminated");
    assert!(error.to_string().contains("DOMContentLoaded"));

    let result = vm
        .eval("String(1 + 1)")
        .expect("isolate should recover after lifecycle event termination");
    assert_eq!(result, "2");
}

#[test]
fn utility_class_names_do_not_synthesize_app_shell_geometry() {
    let mut vm = new_storage_test_vm("https://example.com/");

    let result = eval_with_layout_publications(&mut vm,
            r#"
            (function* () {
              if (!document.documentElement) {
                document.appendChild(document.createElement("html"));
              }
              if (!document.body) {
                document.documentElement.appendChild(document.createElement("body"));
              }
              document.body.innerHTML = "";
              const root = document.createElement("div");
              const app = document.createElement("div");
              app.className = "flex h-svh w-screen flex-col";
              const outer = document.createElement("div");
              outer.className = "relative z-0 flex min-h-0 w-full flex-1";
              const inner = document.createElement("div");
              inner.className = "relative flex min-h-0 w-full flex-1";
              const container = document.createElement("div");
              container.className = "relative flex min-w-0 flex-1 flex-col";
              const scrollRoot = document.createElement("div");
              scrollRoot.className = "group/scroll-root relative flex min-h-0 min-w-0 flex-1 flex-col";
              const main = document.createElement("main");
              const thread = document.createElement("div");
              thread.className = "flex flex-col min-h-full";
              const composer = document.createElement("div");
              composer.className = "flex flex-1 flex-col";
              const message = document.createElement("section");
              message.id = "message";
              composer.appendChild(message);
              thread.appendChild(composer);
              main.appendChild(thread);
              scrollRoot.appendChild(main);
              container.appendChild(scrollRoot);
              inner.appendChild(container);
              outer.appendChild(inner);
              app.appendChild(outer);
              root.appendChild(app);
              document.body.appendChild(root);
              yield; // Publish this scene before reading its geometry.
const outerRect = outer.getBoundingClientRect();
              const innerRect = inner.getBoundingClientRect();
              const scrollRootRect = scrollRoot.getBoundingClientRect();
              const threadRect = thread.getBoundingClientRect();
              const composerRect = composer.getBoundingClientRect();
              const messageRect = message.getBoundingClientRect();
              return JSON.stringify({
                outer: {
                  width: outerRect.width,
                  height: outerRect.height
                },
                inner: {
                  width: innerRect.width,
                  height: innerRect.height
                },
                scrollRoot: {
                  width: scrollRootRect.width,
                  height: scrollRootRect.height
                },
                thread: {
                  top: threadRect.top,
                  width: threadRect.width,
                  height: threadRect.height,
                  clientWidth: thread.clientWidth,
                  clientHeight: thread.clientHeight
                },
                composer: {
                  top: composerRect.top,
                  width: composerRect.width,
                  height: composerRect.height,
                  clientWidth: composer.clientWidth,
                  clientHeight: composer.clientHeight
                },
                message: {
                  top: messageRect.top,
                  width: messageRect.width,
                  height: messageRect.height,
                  offsetTop: message.offsetTop
                }
              });
            })()
            "#,
        )
        .expect("app shell geometry probe should evaluate");

    assert_eq!(
        result,
        r#"{"outer":{"width":1904,"height":0},"inner":{"width":1904,"height":0},"scrollRoot":{"width":1904,"height":0},"thread":{"top":8,"width":1904,"height":0,"clientWidth":1904,"clientHeight":0},"composer":{"top":8,"width":1904,"height":0,"clientWidth":1904,"clientHeight":0},"message":{"top":8,"width":1904,"height":0,"offsetTop":8}}"#
    );
}
#[test]
fn app_shell_geometry_does_not_match_site_specific_names() {
    let mut vm = new_storage_test_vm("https://example.com/");

    let result = eval_with_layout_publications(
        &mut vm,
        r#"
            (function* () {
              if (!document.documentElement) {
                document.appendChild(document.createElement("html"));
              }
              if (!document.body) {
                document.documentElement.appendChild(document.createElement("body"));
              }
              document.body.innerHTML = "";
              const main = document.createElement("main");
              const namedThread = document.createElement("div");
              namedThread.id = "thread";
              const namedComposer = document.createElement("div");
              namedComposer.className = "composer-parent";
              main.appendChild(namedThread);
              main.appendChild(namedComposer);
              document.body.appendChild(main);
              yield; // Publish this scene before reading its geometry.
const threadRect = namedThread.getBoundingClientRect();
              const composerRect = namedComposer.getBoundingClientRect();
              return JSON.stringify({
                thread: {width: threadRect.width, height: threadRect.height},
                composer: {width: composerRect.width, height: composerRect.height}
              });
            })()
            "#,
    )
    .expect("site-specific geometry probe should evaluate");

    assert_eq!(
        result,
        r#"{"thread":{"width":1904,"height":0},"composer":{"width":1904,"height":0}}"#
    );
}

#[test]
fn location_accessors_throw_on_invalid_receivers_without_navigation() {
    let mut vm = new_storage_test_vm("https://example.com/path?x=1");

    let result = vm
        .eval(
            r##"
(() => {
  const probe = callback => {
    try {
      const value = callback();
      return value === undefined ? "undefined" : String(value);
    } catch (error) {
      return `throw:${error && error.name}`;
    }
  };
  const windowLocation = Object.getOwnPropertyDescriptor(window, "location");
    const locationHref = Object.getOwnPropertyDescriptor(location, "href");

  return [
    probe(() => Object.create(window).location),
    probe(() => Reflect.get(window, "location", {})),
    probe(() => windowLocation.get.call({})),
    probe(() => { Object.create(window).location = "#foo"; }),
    probe(() => Reflect.set(window, "location", "#foo", {})),
    probe(() => windowLocation.set.call({}, "#foo")),
    probe(() => { window.location = Symbol(); }),
    probe(() => Object.create(location).href),
    probe(() => Reflect.get(location, "href", {})),
    probe(() => locationHref.get.call({})),
    probe(() => { Object.create(location).href = "#foo"; }),
    probe(() => Reflect.set(location, "href", "#foo", {})),
    probe(() => locationHref.set.call({}, "#foo")),
    probe(() => { location.href = Symbol(); })
  ].join("|");
})()
"##,
        )
        .expect("location invalid receiver probe should evaluate");

    assert_eq!(
        result,
        "throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError"
    );
    assert!(
        vm.take_pending_location_navigation_with_seed().is_none(),
        "invalid location receivers must not queue navigation"
    );

    let setup = vm
        .eval(
            r##"
(() => {
  const iframe = document.createElement("iframe");
  iframe.srcdoc = "<!doctype html><body>child</body>";
  (document.body || document.documentElement || document).appendChild(iframe);
  globalThis.__locationAccessorFrame = iframe;
  return "queued";
})()
"##,
        )
        .expect("same-origin child setup should evaluate");
    assert_eq!(setup, "queued");
    for _ in 0..4 {
        vm.drain_pending_child_frame_work_for_test();
    }

    let result = vm
        .eval(
            r##"
(() => {
  const probe = callback => {
    try {
      const value = callback();
      return value === undefined ? "undefined" : String(value);
    } catch (error) {
      return `throw:${error && error.name}`;
    }
  };
  const childWindow = __locationAccessorFrame.contentWindow;
  const windowLocation = Object.getOwnPropertyDescriptor(childWindow, "location");
  const locationHref = Object.getOwnPropertyDescriptor(childWindow.location, "href");
  return [
    probe(() => Object.create(childWindow).location),
    probe(() => Reflect.get(childWindow, "location", {})),
    probe(() => { Object.create(childWindow).location = "#foo"; }),
    probe(() => Reflect.set(childWindow, "location", "#foo", {})),
    probe(() => { childWindow.location = Symbol(); }),
    probe(() => windowLocation.set.call(childWindow, Symbol())),
    probe(() => { childWindow.location.href = Symbol(); }),
    probe(() => locationHref.set.call(childWindow.location, Symbol()))
  ].join("|");
})()
"##,
        )
        .expect("same-origin child location invalid receiver probe should evaluate");

    assert_eq!(
        result,
        "throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError"
    );
}
#[test]
fn standalone_dialog_handler_without_page_residence_uses_headless_defaults() {
    let mut vm = new_storage_test_vm_without_page_residence("https://dialog-fallback.test/");
    vm._context_host
        .borrow()
        .browser_context_runtime()
        .set_javascript_dialog_handler_enabled(true);

    let result = vm
        .eval(
            r#"
            [
              String(alert("standalone alert")),
              String(confirm("standalone confirm")),
              String(prompt("standalone prompt", "default"))
            ].join("|")
            "#,
        )
        .expect("standalone dialog fallback probe should evaluate");

    assert_eq!(result, "undefined|false|null");
    assert!(
        vm.take_pending_javascript_dialogs().is_empty(),
        "a realm without an exact Page residence must not claim a protocol dialog"
    );
}

#[tokio::test]
async fn shared_dialog_mode_updates_page_vms_created_while_enabled() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).unwrap();
    let context_owner = crate::runtime::RendererBrowserContextRuntime::new();
    let runtime = context_owner.handle();
    runtime.set_javascript_dialog_handler_enabled(true);
    let mut pages = [
        "https://shared-dialogs.test/a",
        "https://shared-dialogs.test/b",
    ]
    .map(|url| {
        crate::runtime::PageVmTaskExecutorTestHarness::new_with_browser_context_runtime(
            url::Url::parse(url).unwrap(),
            &loader,
            runtime.clone(),
        )
    });

    runtime.set_javascript_dialog_handler_enabled(false);
    for page in &mut pages {
        assert!(
            !page
                ._context_host
                .borrow()
                .javascript_dialog_handler_enabled(),
            "an existing VM must observe the shared switch turning off"
        );
        assert_eq!(
            page.eval("[String(alert('shared alert')), String(confirm('shared confirm')), String(prompt('shared prompt', 'default'))].join('|')").unwrap(),
            "undefined|false|null",
        );
    }
    runtime.set_javascript_dialog_handler_enabled(true);
    for page in &pages {
        assert!(
            page._context_host
                .borrow()
                .javascript_dialog_handler_enabled()
        );
    }
    runtime.set_javascript_dialog_handler_enabled(false);
    for page in &pages {
        assert!(
            !page
                ._context_host
                .borrow()
                .javascript_dialog_handler_enabled()
        );
    }
}

#[tokio::test]
async fn sandboxed_child_without_allow_modals_uses_dialog_defaults_without_opening_one() {
    let mut vm = new_storage_test_vm("https://sandbox-dialogs.test/");
    vm.eval(
        r#"
(() => {
  const frame = document.createElement("iframe");
  frame.id = "sandboxed-dialog-frame";
  frame.sandbox = "allow-scripts allow-same-origin";
  frame.srcdoc = `<script>
    function openDialogs() {
      return [
        String(alert("blocked alert")),
        String(confirm("blocked confirm")),
        String(prompt("blocked prompt", "default"))
      ].join("|");
    }
  <\/script>`;
  (document.body || document.documentElement || document).appendChild(frame);
})()
"#,
    )
    .expect("sandboxed dialog child setup should evaluate");
    run_realm_prerequisite_then_expected_child_frame_semantic_turn_for_test(
        &mut vm,
        ChildFrameSemanticTurnKind::NavigationCommit,
        "sandboxed dialog child should commit before its parser script",
    )
    .await;
    run_realm_prerequisite_then_expected_child_frame_semantic_turn_for_test(
        &mut vm,
        ChildFrameSemanticTurnKind::DocumentScriptReady,
        "sandboxed dialog child script should run",
    )
    .await;
    run_child_document_lifecycle_and_host_load_for_test(&mut vm, "sandboxed dialog child").await;

    assert_eq!(
        vm.eval("document.getElementById('sandboxed-dialog-frame').contentWindow.openDialogs()")
            .expect("sandboxed child dialog defaults should evaluate"),
        "undefined|false|null"
    );
    assert!(
        vm.take_pending_javascript_dialogs().is_empty(),
        "a child without allow-modals must not publish a JavaScript dialog"
    );
}
#[tokio::test]
async fn sandboxed_child_with_allow_modals_can_open_a_dialog() {
    let mut vm = new_storage_test_vm("https://sandbox-dialogs.test/");
    vm.eval(
        r#"
(() => {
  const frame = document.createElement("iframe");
  frame.id = "allowed-dialog-frame";
  frame.sandbox = "allow-scripts allow-same-origin allow-modals";
  frame.srcdoc = `<script>
    function openAlert() { return alert("allowed alert"); }
  <\/script>`;
  (document.body || document.documentElement || document).appendChild(frame);
})()
"#,
    )
    .expect("allowed dialog child setup should evaluate");
    run_realm_prerequisite_then_expected_child_frame_semantic_turn_for_test(
        &mut vm,
        ChildFrameSemanticTurnKind::NavigationCommit,
        "allowed dialog child should commit before its parser script",
    )
    .await;
    run_realm_prerequisite_then_expected_child_frame_semantic_turn_for_test(
        &mut vm,
        ChildFrameSemanticTurnKind::DocumentScriptReady,
        "allowed dialog child script should run",
    )
    .await;
    run_child_document_lifecycle_and_host_load_for_test(&mut vm, "allowed dialog child").await;

    assert_eq!(
        vm.eval(
            "String(document.getElementById('allowed-dialog-frame').contentWindow.openAlert())"
        )
        .expect("allowed child dialog should evaluate"),
        "undefined"
    );
    let dialogs = vm.take_pending_javascript_dialogs();
    assert_eq!(dialogs.len(), 1);
    assert_eq!(dialogs[0].dialog_type(), "alert");
    assert_eq!(dialogs[0].message(), "allowed alert");
}

#[test]
fn notification_permission_tracks_permission_overrides_and_request_permission() {
    fn notifications_override(
        setting: &str,
    ) -> crate::protocol_types::PermissionOverrideRegistration {
        crate::protocol_types::PermissionOverrideRegistration {
            permission: serde_json::Value::String("notifications".to_owned()),
            setting: setting.to_owned(),
            origin: None,
            embedded_origin: None,
        }
    }

    fn request_permission_result(vm: &mut ScriptVm) -> String {
        vm.eval(
            r#"
            (() => {
              globalThis.__notificationPermissionRequest = "pending";
              Notification.requestPermission().then(
                value => { globalThis.__notificationPermissionRequest = value; },
                error => {
                  globalThis.__notificationPermissionRequest = "error:" + error.name;
                }
              );
            })()
            "#,
        )
        .expect("Notification.requestPermission probe should evaluate");
        vm.eval("String(globalThis.__notificationPermissionRequest)")
            .expect("Notification.requestPermission result should evaluate")
    }

    let mut vm = new_storage_test_vm("https://example.com/notification-permission");
    assert_eq!(
        vm.eval("Notification.permission")
            .expect("Notification.permission should evaluate"),
        "default"
    );
    assert_eq!(request_permission_result(&mut vm), "default");

    vm.set_permission_overrides(&[notifications_override("granted")]);
    assert_eq!(
        vm.eval("Notification.permission")
            .expect("Notification.permission override should evaluate"),
        "granted"
    );
    assert_eq!(request_permission_result(&mut vm), "granted");

    vm.set_permission_overrides(&[notifications_override("denied")]);
    assert_eq!(
        vm.eval("Notification.permission")
            .expect("Notification.permission denied override should evaluate"),
        "denied"
    );
    assert_eq!(request_permission_result(&mut vm), "denied");

    let mut insecure_vm = new_storage_test_vm("http://insecure-notification.test/");
    insecure_vm.set_permission_overrides(&[notifications_override("granted")]);
    assert_eq!(
        insecure_vm
            .eval("Notification.permission")
            .expect("insecure Notification.permission should evaluate"),
        "denied"
    );
    assert_eq!(request_permission_result(&mut insecure_vm), "denied");
}
