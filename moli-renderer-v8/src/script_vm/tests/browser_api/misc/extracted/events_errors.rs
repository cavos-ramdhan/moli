use super::*;

#[test]
fn host_dispatched_events_ignore_user_replaced_event_constructor() {
    let mut vm = new_storage_test_vm("https://host-event-constructor.test/");

    vm.exec(
        r##"
        const IntrinsicEvent = Event;
        window.__hostEventProbe = [];
        window.Event = function Event() {
            window.__hostEventProbe.push("replacement-called");
            throw new Error("user Event constructor should not run");
        };
        document.addEventListener("DOMContentLoaded", event => {
            const methods = [
                "preventDefault",
                "stopPropagation",
                "stopImmediatePropagation",
                "composedPath"
            ];
            window.__hostEventProbe.push({
                type: event.type,
                trusted: event.isTrusted,
                target: event.target === document,
                currentTarget: event.currentTarget === document,
                bubbles: event.bubbles,
                cancelable: event.cancelable,
                intrinsicPrototype:
                    Object.getPrototypeOf(event) === IntrinsicEvent.prototype,
                intrinsicInstance: event instanceof IntrinsicEvent,
                ownMethods: methods.filter(name => Object.hasOwn(event, name)),
                inheritedMethods: methods.every(
                    name => event[name] === IntrinsicEvent.prototype[name]
                ),
                ownCancelBubble: Object.hasOwn(event, "cancelBubble"),
                ownReturnValue: Object.hasOwn(event, "returnValue"),
                ownTimeStamp: Object.hasOwn(event, "timeStamp"),
                ownIsTrusted: Object.hasOwn(event, "isTrusted"),
                keys: Object.keys(event)
            });
        });
        "##,
        None,
    )
    .expect("listener registration should succeed");

    vm.dispatch_document_lifecycle_event("DOMContentLoaded")
        .expect("DOMContentLoaded dispatch should not call replaced Event constructor");

    let result = vm
        .eval("JSON.stringify(window.__hostEventProbe)")
        .expect("host event probe should be readable");

    assert_eq!(
        result,
        r#"[{"type":"DOMContentLoaded","trusted":true,"target":true,"currentTarget":true,"bubbles":true,"cancelable":false,"intrinsicPrototype":true,"intrinsicInstance":true,"ownMethods":[],"inheritedMethods":true,"ownCancelBubble":false,"ownReturnValue":false,"ownTimeStamp":false,"ownIsTrusted":true,"keys":["isTrusted"]}]"#
    );
}

#[tokio::test]
async fn showing_popover_focuses_autofocus_descendant_before_toggle_event() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://popover-autofocus.test/");

    let before = vm
        .eval(
            r#"
            (() => {
              const html = document.documentElement || document.appendChild(document.createElement("html"));
              const body = document.body || html.appendChild(document.createElement("body"));
              const button = document.createElement("button");
              const popover = document.createElement("div");
              const focusTarget = document.createElement("button");
              popover.setAttribute("popover", "");
              focusTarget.autofocus = true;
              popover.appendChild(focusTarget);
              body.append(button, popover);
              globalThis.__lmPopoverFocusEvents = [];
              popover.addEventListener("beforetoggle", e => globalThis.__lmPopoverFocusEvents.push(`${e.type}:${e.oldState}->${e.newState}`));
              popover.addEventListener("toggle", e => globalThis.__lmPopoverFocusEvents.push(`${e.type}:${e.oldState}->${e.newState}`));
              button.addEventListener("blur", () => globalThis.__lmPopoverFocusEvents.push("button blur"));
              focusTarget.addEventListener("focus", () => globalThis.__lmPopoverFocusEvents.push("focusTarget focus"));
              button.focus();
              popover.showPopover();
              return globalThis.__lmPopoverFocusEvents.join("|");
            })()
            "#,
        )
        .expect("popover autofocus setup should evaluate");

    assert_eq!(
        before,
        "beforetoggle:closed->open|button blur|focusTarget focus"
    );

    assert!(!vm.has_ready_timeout());
    assert!(
        vm.run_one_dom_manipulation_task_executor_turn(
            PageDomManipulationTestFamily::ElementToggle,
            &loader,
        )
        .await
        .expect("queued popover toggle task should run")
    );

    let after = vm
        .eval(
            r#"
            (() => globalThis.__lmPopoverFocusEvents.join("|"))()
            "#,
        )
        .expect("popover autofocus event order should evaluate");

    assert_eq!(
        after,
        "beforetoggle:closed->open|button blur|focusTarget focus|toggle:closed->open"
    );
}
#[tokio::test]
async fn removing_open_popover_preserves_queued_opening_event() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://popover-removal-events.test/");

    let before = vm
        .eval(
            r#"
            (() => {
              const html = document.documentElement || document.appendChild(document.createElement("html"));
              const body = document.body || html.appendChild(document.createElement("body"));
              const popover = document.createElement("div");
              popover.popover = "auto";
              body.append(popover);
              globalThis.__lmPopoverRemovalEvents = [];
              popover.addEventListener("beforetoggle", event => {
                globalThis.__lmPopoverRemovalEvents.push(
                  `${event.type}:${event.oldState}->${event.newState}:${event.cancelable}`
                );
              });
              popover.addEventListener("toggle", event => {
                globalThis.__lmPopoverRemovalEvents.push(
                  `${event.type}:${event.oldState}->${event.newState}:${event.cancelable}`
                );
              });
              popover.showPopover();
              return popover.matches(":popover-open");
            })()
            "#,
        )
        .expect("popover removal event setup should evaluate");

    assert_eq!(before, "true");

    let removed = vm
        .eval(
            r#"
            (() => {
              const popover = document.querySelector("[popover]");
              popover.remove();
              return [
                globalThis.__lmPopoverRemovalEvents.join("|"),
                popover.matches(":popover-open")
              ].join(";");
            })()
            "#,
        )
        .expect("popover removal should evaluate");

    assert_eq!(removed, "beforetoggle:closed->open:true;false");

    assert!(!vm.has_ready_timeout());
    assert!(
        vm.run_one_dom_manipulation_task_executor_turn(
            PageDomManipulationTestFamily::ElementToggle,
            &loader,
        )
        .await
        .expect("queued popover opening task should survive removal")
    );
    assert!(
        !vm.run_one_dom_manipulation_task_executor_turn(
            PageDomManipulationTestFamily::ElementToggle,
            &loader,
        )
        .await
        .expect("removal should not queue another toggle task")
    );

    let after = vm
        .eval(
            r#"
            (() => globalThis.__lmPopoverRemovalEvents.join("|"))()
            "#,
        )
        .expect("popover removal event log should evaluate");

    assert_eq!(
        after,
        "beforetoggle:closed->open:true|toggle:closed->open:false"
    );
}
#[tokio::test]
async fn popover_toggle_events_coalesce_within_one_task() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm("https://popover-toggle-coalesce.test/");

    let before = vm
        .eval(
            r#"
            (() => {
              const popover = document.createElement("div");
              popover.setAttribute("popover", "");
              const html = document.documentElement || document.appendChild(document.createElement("html"));
              (document.body || html.appendChild(document.createElement("body"))).appendChild(popover);
              globalThis.__lmPopoverToggleEvents = [];
              popover.addEventListener("toggle", event => {
                globalThis.__lmPopoverToggleEvents.push(`${event.oldState}->${event.newState}`);
              });
              popover.showPopover();
              popover.hidePopover();
              popover.showPopover();
              return [
                popover.matches(":popover-open"),
                globalThis.__lmPopoverToggleEvents.length
              ].join("|");
            })()
            "#,
        )
        .expect("popover coalescing setup should evaluate");

    assert_eq!(before, "true|0");

    assert!(!vm.has_ready_timeout());
    assert!(
        vm.run_one_dom_manipulation_task_executor_turn(
            PageDomManipulationTestFamily::ElementToggle,
            &loader,
        )
        .await
        .expect("coalesced popover toggle task should run")
    );
    assert!(
        !vm.run_one_dom_manipulation_task_executor_turn(
            PageDomManipulationTestFamily::ElementToggle,
            &loader,
        )
        .await
        .expect("coalesced popover source should drain after one live task")
    );

    let after = vm
        .eval(
            r#"
            (() => globalThis.__lmPopoverToggleEvents.join("|"))()
            "#,
        )
        .expect("popover coalesced event probe should evaluate");

    assert_eq!(after, "closed->open");
}
#[test]
fn exec_with_script_url_sets_outer_error_stack_source_name() {
    let page_url = Url::parse("https://example.com/path/page.html").expect("page url");
    let mut vm = new_storage_test_vm(page_url.as_str());

    vm.exec(
        r#"
        (() => {
            try {
                throw new Error("outer-probe");
            } catch (error) {
                globalThis.__outerStackSourceProbe = String(error.stack);
            }
        })();
        "#,
        Some(&page_url),
    )
    .expect("script execution should succeed");

    let stack = vm
        .eval("globalThis.__outerStackSourceProbe")
        .expect("outer stack probe should evaluate");

    assert!(
        stack.contains(page_url.as_str()),
        "outer stack should include script resource name: {stack}"
    );
}

#[test]
fn location_navigation_throws_syntax_error_for_unparseable_urls() {
    let mut vm = new_storage_test_vm("https://example.com/path?x=1#frag");

    let result = vm
        .eval(
            r#"
(() => {
  const originalHref = location.href;
  const probe = callback => {
    try {
      callback();
      return "returned";
    } catch (error) {
      return `${error.name}:${error.code}:${error instanceof DOMException}`;
    }
  };

  return JSON.stringify({
    assign: probe(() => location.assign("http://:")),
    replace: probe(() => location.replace("//")),
    href: probe(() => { location.href = "http://:"; }),
    windowLocation: probe(() => { window.location = "http://:"; }),
    documentLocation: probe(() => { document.location = "http://:"; }),
    unchanged: location.href === originalHref
  });
})()
"#,
        )
        .expect("invalid Location navigation probe should evaluate");

    assert_eq!(
        result,
        r#"{"assign":"SyntaxError:12:true","replace":"SyntaxError:12:true","href":"SyntaxError:12:true","windowLocation":"SyntaxError:12:true","documentLocation":"SyntaxError:12:true","unchanged":true}"#
    );
    assert!(
        vm.take_pending_location_navigation_with_seed().is_none(),
        "invalid Location navigation must not queue navigation"
    );
}

#[test]
fn location_protocol_setter_rejects_invalid_schemes_without_navigation() {
    let mut vm = new_storage_test_vm("https://example.com/path?x=1#frag");

    let result = vm
        .eval(
            r#"
(() => {
  const originalHref = location.href;
  const invalid = [
    "", "\u0000", "\u0001", "\u000c", " ", "!", "\u007f",
    "\u0080", "\u00ff", ":", "\u2020", "x!", "1http"
  ];
  const errors = invalid.map(value => {
    try {
      location.protocol = value;
      return "returned";
    } catch (error) {
      return `${error.name}:${error.code}:${error instanceof DOMException}`;
    }
  });
  return JSON.stringify({
    allSyntaxErrors: errors.every(value => value === "SyntaxError:12:true"),
    hrefUnchanged: location.href === originalHref
  });
})()
"#,
        )
        .expect("invalid Location protocol probe should evaluate");

    assert_eq!(result, r#"{"allSyntaxErrors":true,"hrefUnchanged":true}"#);
    assert!(
        vm.take_pending_location_navigation_with_seed().is_none(),
        "invalid Location protocols must not queue navigation"
    );
}

#[test]
fn location_protocol_setter_uses_scheme_state_override_navigation_rules() {
    let original = "http://example.com/path?x=1#frag";
    let mut same_vm = new_storage_test_vm(original);
    same_vm
        .eval(r#"location.protocol = "ht\ntp:gunk"; "queued""#)
        .expect("same Location protocol probe should evaluate");
    assert_eq!(
        same_vm
            .take_pending_location_navigation_with_seed()
            .expect("same protocol assignment should still navigate")
            .url
            .as_str(),
        original
    );

    let mut changed_vm = new_storage_test_vm(original);
    changed_vm
        .eval(r#"location.protocol = "https::::"; "queued""#)
        .expect("changed Location protocol probe should evaluate");
    assert_eq!(
        changed_vm
            .take_pending_location_navigation_with_seed()
            .expect("HTTP(S) protocol assignment should navigate")
            .url
            .as_str(),
        "https://example.com/path?x=1#frag"
    );
}

#[test]
fn location_protocol_setter_navigates_after_rejected_scheme_changes() {
    for (original, scheme) in [
        ("http://example.com/path?x=1#frag", "data"),
        ("http://example.com/path?x=1#frag", "x"),
        ("http://example.com/path?x=1#frag", "http+x"),
        ("https://example.com/path?x=1#frag", "data:gunk"),
        ("http://example.com:8080/path?x=1#frag", "file"),
        ("https://example.com:8443/path?x=1#frag", "file"),
        ("http://user@example.com/path?x=1#frag", "file"),
        ("http://:password@example.com/path?x=1#frag", "file"),
    ] {
        let mut vm = new_storage_test_vm(original);
        let result = vm
            .eval(&format!(
                "location.protocol = {}; location.href",
                serde_json::to_string(scheme).unwrap()
            ))
            .expect("incompatible scheme assignment should not throw");
        assert_eq!(result, original, "{original} -> {scheme}");
        let navigation = vm
            .take_pending_location_navigation_with_seed()
            .unwrap_or_else(|| panic!("{original} -> {scheme} must still navigate"));
        assert_eq!(navigation.url.as_str(), original);
    }
}

#[test]
fn location_protocol_setter_does_not_navigate_non_http_results() {
    for (original, scheme) in [
        ("http://example.com/path?x=1#frag", "ftp"),
        ("http://example.com/path?x=1#frag", "ws"),
        ("http://example.com/path?x=1#frag", "wss"),
        ("http://example.com/path?x=1#frag", "file"),
        ("http://:@example.com/path?x=1#frag", "file"),
        ("http://example.com:80/path?x=1#frag", "file"),
        ("https://example.com:443/path?x=1#frag", "file"),
        ("about:blank", "https"),
        ("file:///path", "https"),
    ] {
        let mut vm = new_storage_test_vm(original);
        vm.eval(&format!(
            "location.protocol = {}",
            serde_json::to_string(scheme).unwrap()
        ))
        .expect("valid scheme assignment should not throw");
        assert!(
            vm.take_pending_location_navigation_with_seed().is_none(),
            "{original} -> {scheme} must not navigate"
        );
    }
}
