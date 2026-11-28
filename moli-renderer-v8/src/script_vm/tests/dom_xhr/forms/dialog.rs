use super::*;

// Match the real-input Chromium probe: Escape itself does not grant history
// activation, so establish it with an ordinary trusted key first.
#[cfg(feature = "devtools")]
fn press_dialog_escape(vm: &mut ScriptVm) {
    for (event, key, code) in [
        ("keydown", "a", "KeyA"),
        ("keyup", "a", "KeyA"),
        ("keydown", "Escape", "Escape"),
        ("keyup", "Escape", "Escape"),
    ] {
        vm.dispatch_key_event(event, key, code, "", 0, false, false)
            .unwrap();
    }
}

#[tokio::test]
async fn dialog_form_submission_closes_with_submitter_result_and_queues_reentrant_close_events() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://dialog-form-submission.test/",
        &loader,
    );

    let before_close_events = vm
        .eval(
            r#"
(() => {
  const host = document.body || document.documentElement || document;
  const dialog = document.createElement('dialog');
  const form = document.createElement('form');
  form.method = 'dialog';
  const goodbye = document.createElement('input');
  goodbye.type = 'submit';
  goodbye.setAttribute('value', 'Goodbye');
  const hello = document.createElement('input');
  hello.type = 'submit';
  hello.setAttribute('value', 'Hello');
  form.append(goodbye, hello);
  dialog.appendChild(form);
  host.appendChild(dialog);

  globalThis.__dialogCloseEvents = [];
  dialog.returnValue = 'seed';
  dialog.close('ignored');
  const closedNoop = [dialog.returnValue, dialog.hasAttribute('returnvalue')];

  dialog.addEventListener('close', event => {
    __dialogCloseEvents.push([
      dialog.returnValue,
      event.isTrusted,
      event.bubbles,
      event.cancelable
    ]);
    if (__dialogCloseEvents.length === 1) {
      dialog.show();
      hello.click();
    }
  });

  dialog.show();
  goodbye.click();
  globalThis.__dialogProbe = {dialog, closedNoop};
  return JSON.stringify({
    closedNoop,
    open: dialog.open,
    returnValue: dialog.returnValue,
    contentAttribute: dialog.getAttribute('returnvalue'),
    events: __dialogCloseEvents
  });
})()
"#,
        )
        .expect("dialog form submission setup should evaluate");

    assert_eq!(
        before_close_events,
        r#"{"closedNoop":["seed",false],"open":false,"returnValue":"Goodbye","contentAttribute":null,"events":[]}"#
    );

    assert!(
        !vm.has_ready_timeout(),
        "dialog close must not create a synthetic Page timer"
    );
    assert!(
        vm.run_one_user_interaction_executor_turn(&loader)
            .await
            .expect("first queued dialog close event should run")
    );
    let after_first_close_event = vm
        .eval(
            r#"JSON.stringify({
  open: __dialogProbe.dialog.open,
  returnValue: __dialogProbe.dialog.returnValue,
  events: __dialogCloseEvents
})"#,
        )
        .expect("first dialog close event state should evaluate");
    assert_eq!(
        after_first_close_event,
        r#"{"open":false,"returnValue":"Hello","events":[["Goodbye",true,false,false]]}"#
    );

    assert!(
        vm.run_one_user_interaction_executor_turn(&loader)
            .await
            .expect("second queued dialog close event should run")
    );
    let after_second_close_event = vm
        .eval("JSON.stringify(__dialogCloseEvents)")
        .expect("second dialog close event state should evaluate");
    assert_eq!(
        after_second_close_event,
        r#"[["Goodbye",true,false,false],["Hello",true,false,false]]"#
    );
}

#[cfg(feature = "devtools")]
#[test]
fn dialog_escape_follows_modal_open_order() {
    for (options, expected) in [
        (r#"{}"#, r#"{"open":[true,false],"cancels":["second"]}"#),
        (
            r#"{"openOrder":["second","first"]}"#,
            r#"{"open":[false,true],"cancels":["first"]}"#,
        ),
        (
            r#"{"creationOrder":["second","first"]}"#,
            r#"{"open":[true,false],"cancels":["second"]}"#,
        ),
        (
            r#"{"creationOrder":["second","first"],"openOrder":["second","first"]}"#,
            r#"{"open":[false,true],"cancels":["first"]}"#,
        ),
        (
            r#"{"reopen":"first"}"#,
            r#"{"open":[false,true],"cancels":["first"]}"#,
        ),
        (
            r#"{"creationOrder":["second","first"],"openOrder":["second","first"],"reopen":"second"}"#,
            r#"{"open":[true,false],"cancels":["second"]}"#,
        ),
        (
            r#"{"repeat":"first"}"#,
            r#"{"open":[true,false],"cancels":["second"]}"#,
        ),
        (
            r#"{"openOrder":["second","first"],"repeat":"second"}"#,
            r#"{"open":[false,true],"cancels":["first"]}"#,
        ),
    ] {
        let mut vm = new_storage_test_vm("https://dialog-modal-order.test/");
        vm.eval(&format!(
            "globalThis.dialogProbe = ({})({options})",
            include_str!("dialog_escape_order.js")
        ))
        .unwrap();
        press_dialog_escape(&mut vm);
        assert_eq!(
            vm.eval("JSON.stringify(dialogProbe.state())").unwrap(),
            expected,
            "options {options}"
        );
    }
}

#[cfg(feature = "devtools")]
#[test]
fn dialog_escape_cancellation_preserves_modal_order() {
    let mut vm = new_storage_test_vm("https://dialog-cancel-modal-order.test/");
    vm.eval(&format!(
        "globalThis.dialogProbe = ({})({{openOrder:['second','first'], blockKeydown:true}})",
        include_str!("dialog_escape_order.js")
    ))
    .unwrap();
    for (prepare, expected) in [
        ("", r#"{"open":[true,true],"cancels":[]}"#),
        (
            "dialogProbe.blockKeydown=false;dialogProbe.blockCancel=true",
            r#"{"open":[true,true],"cancels":["first"]}"#,
        ),
        (
            "dialogProbe.blockCancel=false",
            r#"{"open":[false,true],"cancels":["first","first"]}"#,
        ),
        (
            "",
            r#"{"open":[false,false],"cancels":["first","first","second"]}"#,
        ),
    ] {
        vm.eval(prepare).unwrap();
        press_dialog_escape(&mut vm);
        assert_eq!(
            vm.eval("JSON.stringify(dialogProbe.state())").unwrap(),
            expected
        );
    }
}

#[cfg(feature = "devtools")]
#[test]
fn dialog_escape_untrusted_keydown_keeps_modal_order() {
    let mut vm = new_storage_test_vm("https://dialog-untrusted-escape.test/");
    vm.eval(&format!(
        "globalThis.dialogProbe = ({})({{openOrder:['second','first']}})",
        include_str!("dialog_escape_order.js")
    ))
    .unwrap();
    assert_eq!(
        vm.eval(
            "dialogProbe.dialogs.first.dispatchEvent(new KeyboardEvent('keydown', {key:'Escape', code:'Escape', bubbles:true, cancelable:true})); JSON.stringify(dialogProbe.state())"
        )
        .unwrap(),
        r#"{"open":[true,true],"cancels":[]}"#
    );
    press_dialog_escape(&mut vm);
    assert_eq!(
        vm.eval("JSON.stringify(dialogProbe.state())").unwrap(),
        r#"{"open":[false,true],"cancels":["first"]}"#
    );
}

#[cfg(feature = "devtools")]
#[test]
fn dialog_escape_uses_internal_keyboard_key() {
    for replace_prototype in [false, true] {
        for (key, code, spoof, expected_open, expected_cancels) in [
            ("a", "KeyA", "Escape", true, 0),
            ("Escape", "Escape", "x", false, 1),
        ] {
            let mut vm = new_storage_test_vm("https://dialog-escape-internal-key.test/");
            vm.eval(&format!(
                r#"
globalThis.dialogProbe = ({fixture})({{openOrder:['first']}});
globalThis.keyReads = 0;
document.addEventListener('keydown', event => {{
  const target = {replace_prototype} ? KeyboardEvent.prototype : event;
  Object.defineProperty(target, 'key', {{configurable:true, get() {{
    keyReads++;
    return '{spoof}';
  }}}});
}});
"#,
                fixture = include_str!("dialog_escape_order.js"),
            ))
            .unwrap();
            vm.dispatch_key_event("keydown", key, code, "", 0, false, false)
                .unwrap();
            assert_eq!(
                vm.eval("JSON.stringify([dialogProbe.dialogs.first.open, dialogProbe.state().cancels.length, keyReads])")
                    .unwrap(),
                format!("[{expected_open},{expected_cancels},0]"),
                "key {key}, public key {spoof}, prototype override {replace_prototype}"
            );
        }
    }
}

#[cfg(feature = "devtools")]
#[tokio::test]
async fn dialog_escape_cancel_reentry_is_bound_to_original_opening() {
    for (action, expected, queues_close) in [
        ("dialog.close(); dialog.showModal()", "[true,false]", true),
        ("dialog.close(); dialog.show()", "[true,false]", true),
        ("dialog.close()", "[false,false]", true),
        (
            "dialogProbe.dialogs.second.showModal()",
            "[false,true]",
            true,
        ),
        ("dialog.showModal()", "[false,false]", true),
        (
            "dialog.removeAttribute('open'); dialog.setAttribute('open', '')",
            "[true,false]",
            false,
        ),
        (
            "dialog.setAttribute('open', 'still-open')",
            "[false,false]",
            true,
        ),
        (
            "dialog.setAttributeNS('urn:probe', 'x:open', ''); dialog.removeAttributeNS('urn:probe', 'open')",
            "[false,false]",
            true,
        ),
    ] {
        let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).unwrap();
        let mut vm = new_storage_page_task_executor_test_vm_with_loader(
            "https://dialog-escape-reentrant-cancel.test/",
            &loader,
        );
        vm.eval(&format!(
            r#"
globalThis.dialogProbe = ({fixture})({{openOrder:['first']}});
dialogProbe.dialogs.first.addEventListener('cancel', () => {{
  const dialog = dialogProbe.dialogs.first;
  {action};
}}, {{once:true}});
"#,
            fixture = include_str!("dialog_escape_order.js"),
        ))
        .unwrap();
        press_dialog_escape(&mut vm);
        assert_eq!(
            vm.eval(
                "JSON.stringify([dialogProbe.dialogs.first.open, dialogProbe.dialogs.second.open])"
            )
            .unwrap(),
            expected,
            "cancel action: {action}"
        );
        assert_eq!(
            vm.run_one_user_interaction_executor_turn(&loader)
                .await
                .unwrap(),
            queues_close,
            "cancel action: {action}"
        );
        assert_eq!(
            vm.eval("JSON.stringify(dialogProbe.events.map(event => event.type))")
                .unwrap(),
            if queues_close {
                r#"["cancel","close"]"#
            } else {
                r#"["cancel"]"#
            },
            "cancel action: {action}"
        );
        assert!(
            !vm.run_one_user_interaction_executor_turn(&loader)
                .await
                .unwrap(),
            "cancel action must not queue a second close: {action}"
        );
    }
}

#[cfg(feature = "devtools")]
#[test]
fn dialog_escape_after_adoption_uses_destination_registration() {
    for explicit_removal in [false, true] {
        let mut vm = new_storage_test_vm("https://dialog-escape-adoption.test/");
        vm.eval(&format!(
            r#"
globalThis.dialogProbe = ({fixture})({{openOrder:['first']}});
const frame = document.body.appendChild(document.createElement('iframe'));
const dialog = dialogProbe.dialogs.first;
if ({explicit_removal}) dialog.remove();
frame.contentDocument.body.appendChild(dialog);
dialog.removeAttribute('open');
dialog.showModal();
dialog.querySelector('button').focus();
"#,
            fixture = include_str!("dialog_escape_order.js"),
        ))
        .unwrap();
        press_dialog_escape(&mut vm);
        assert_eq!(
            vm.eval("JSON.stringify(dialogProbe.state())").unwrap(),
            r#"{"open":[false,false],"cancels":["first"]}"#
        );
    }
}

#[cfg(feature = "devtools")]
#[test]
fn dialog_escape_after_atomic_move_keeps_original_opening_order() {
    let mut vm = new_storage_test_vm("https://dialog-escape-atomic-move.test/");
    vm.eval(&format!(
        r#"
globalThis.dialogProbe = ({fixture})({{}});
const destination = document.body.appendChild(document.createElement('div'));
destination.moveBefore(dialogProbe.dialogs.first, null);
dialogProbe.dialogs.second.querySelector('button').focus();
"#,
        fixture = include_str!("dialog_escape_order.js"),
    ))
    .unwrap();
    press_dialog_escape(&mut vm);
    assert_eq!(
        vm.eval("JSON.stringify(dialogProbe.state())").unwrap(),
        r#"{"open":[true,false],"cancels":["second"]}"#
    );
    vm.eval("dialogProbe.dialogs.first.querySelector('button').focus()")
        .unwrap();
    press_dialog_escape(&mut vm);
    assert_eq!(
        vm.eval("JSON.stringify(dialogProbe.state())").unwrap(),
        r#"{"open":[false,false],"cancels":["second","first"]}"#
    );
}

#[cfg(feature = "devtools")]
#[test]
fn dialog_escape_respects_closedby_policy() {
    for (attribute, expected_open) in [
        (None, false),
        (Some("none"), true),
        (Some("NONE"), true),
        (Some(" none "), false),
        (Some("closerequest"), false),
        (Some("any"), false),
        (Some("invalid"), false),
    ] {
        let mut vm = new_storage_test_vm("https://dialog-escape-closedby.test/");
        vm.eval(&format!(
            r#"
globalThis.dialogProbe = ({fixture})({{openOrder:['first']}});
const closedby = {attribute};
if (closedby !== null) dialogProbe.dialogs.first.setAttribute('closedby', closedby);
"#,
            fixture = include_str!("dialog_escape_order.js"),
            attribute = serde_json::to_string(&attribute).unwrap(),
        ))
        .unwrap();
        press_dialog_escape(&mut vm);
        assert_eq!(
            vm.eval("JSON.stringify([dialogProbe.dialogs.first.open, dialogProbe.state().cancels.length])").unwrap(),
            format!("[{expected_open},{}]", u8::from(!expected_open)),
            "closedby={attribute:?}"
        );
        // A policy that disables user closure does not disable script closure.
        vm.eval("dialogProbe.dialogs.first.close()").unwrap();
        assert_eq!(vm.eval("dialogProbe.dialogs.first.open").unwrap(), "false");
    }
}

#[cfg(feature = "devtools")]
#[test]
fn dialog_escape_rechecks_closedby_after_keyboard_and_cancel_listeners() {
    for (event, initial, action, expected_open, expected_cancels) in [
        (
            "keydown",
            "closerequest",
            "setAttribute('closedby', 'none')",
            true,
            0,
        ),
        ("keydown", "none", "removeAttribute('closedby')", false, 1),
        (
            "cancel",
            "closerequest",
            "setAttribute('closedby', 'none')",
            true,
            1,
        ),
    ] {
        let mut vm = new_storage_test_vm("https://dialog-escape-dynamic-closedby.test/");
        vm.eval(&format!(
            r#"
globalThis.dialogProbe = ({fixture})({{openOrder:['first']}});
const dialog = dialogProbe.dialogs.first;
dialog.setAttribute('closedby', '{initial}');
const target = '{event}' === 'keydown' ? document : dialog;
target.addEventListener('{event}', () => dialog.{action});
"#,
            fixture = include_str!("dialog_escape_order.js"),
        ))
        .unwrap();
        press_dialog_escape(&mut vm);
        assert_eq!(
            vm.eval("JSON.stringify([dialogProbe.dialogs.first.open, dialogProbe.state().cancels.length])").unwrap(),
            format!("[{expected_open},{expected_cancels}]"),
            "{event}: {action}"
        );
    }
}

#[cfg(feature = "devtools")]
#[test]
fn dialog_escape_closedby_ignores_namespaced_attributes() {
    for (on_cancel, policy, expected_open) in [
        (
            false,
            "dialog.setAttributeNS('urn:probe', 'closedby', 'none');",
            false,
        ),
        (
            false,
            "dialog.setAttributeNS('urn:probe', 'closedby', 'any');
             dialog.setAttributeNS(null, 'closedby', 'none');",
            true,
        ),
        (
            false,
            "dialog.setAttributeNS(null, 'closedby', 'none');
             dialog.setAttributeNS('urn:probe', 'closedby', 'any');",
            true,
        ),
        (
            true,
            "dialog.setAttributeNS('urn:probe', 'closedby', 'none');",
            false,
        ),
        (
            true,
            "dialog.setAttributeNS('urn:probe', 'closedby', 'any');
             dialog.setAttributeNS(null, 'closedby', 'none');",
            true,
        ),
    ] {
        let mut vm = new_storage_test_vm("https://dialog-escape-closedby-namespace.test/");
        vm.eval(&format!(
            r#"
globalThis.dialogProbe = ({fixture})({{openOrder:['first']}});
const dialog = dialogProbe.dialogs.first;
const setPolicy = () => {{ {policy} }};
if ({on_cancel}) dialog.addEventListener('cancel', setPolicy);
else setPolicy();
"#,
            fixture = include_str!("dialog_escape_order.js"),
        ))
        .unwrap();
        press_dialog_escape(&mut vm);
        let expected_cancels = u8::from(on_cancel || !expected_open);
        assert_eq!(
            vm.eval("JSON.stringify([dialogProbe.dialogs.first.open, dialogProbe.state().cancels.length])").unwrap(),
            format!("[{expected_open},{expected_cancels}]"),
            "on_cancel={on_cancel}: {policy}"
        );
    }
}

#[cfg(feature = "devtools")]
#[test]
fn dialog_escape_does_not_bypass_top_modal_closedby_none() {
    // This covers the current modal-only close-request selection. Chromium can
    // skip a disabled watcher and reach another enabled watcher in the same
    // group; CloseWatcher registration order and grouping remain follow-ups.
    let mut vm = new_storage_test_vm("https://dialog-escape-disabled-top.test/");
    vm.eval(&format!(
        r#"
globalThis.dialogProbe = ({fixture})({{}});
dialogProbe.dialogs.second.setAttribute('closedby', 'none');
"#,
        fixture = include_str!("dialog_escape_order.js"),
    ))
    .unwrap();
    press_dialog_escape(&mut vm);
    assert_eq!(
        vm.eval("JSON.stringify(dialogProbe.state())").unwrap(),
        r#"{"open":[true,true],"cancels":[]}"#
    );
}
