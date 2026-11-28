use super::*;

#[test]
fn message_channel_construction_keeps_popup_realm_with_ambient_child_marker() {
    let mut vm = new_storage_test_vm("https://message-channel-realm-binding.test/");
    vm.eval(
        r#"
(() => {
  const frame = document.createElement("iframe");
  frame.srcdoc = "<!doctype html><body>child</body>";
  (document.body || document.documentElement || document).appendChild(frame);
  globalThis.__messageChannelRealmPopup = open(
    "about:blank",
    "message-channel-realm-popup"
  );
  return "ready";
})()
"#,
    )
    .expect("MessageChannel realm-binding setup should evaluate");

    let (child_handle, popup_id, popup_owner) = {
        let host = vm._context_host.borrow();
        let child_handle = host.child_browsing_context_handles_in_document_order()[0];
        let popup_id = host.open_lightweight_popup_ids()[0];
        let local_window_id = host
            .current_lightweight_popup_local_window_id(popup_id)
            .expect("popup LocalWindow should exist");
        (
            child_handle,
            popup_id,
            crate::native_bridge::WindowExecutionContextOwner::LightweightPopup {
                popup_id,
                local_window_id,
            },
        )
    };

    let top_context_ptr =
        &vm.current_main_world().unwrap().context as *const v8::Global<v8::Context>;
    vm.with_context_scope_by_ptr(top_context_ptr, |scope, _host_ptr| {
        let _previous_child =
            crate::native_bridge::enter_active_child_window_scope(scope, Some(child_handle));
        let _previous_popup =
            crate::native_bridge::enter_active_lightweight_popup_scope(scope, popup_id);
        Ok(())
    })
    .expect("overlapping ambient owner markers should install");

    let result = vm
        .eval(
            r#"
(() => {
  const channel = new MessageChannel();
  return [
    channel.port1 instanceof MessagePort,
    channel.port2 instanceof MessagePort
  ].join("|");
})()
"#,
        )
        .expect("MessageChannel should construct in the popup realm");

    vm.with_context_scope_by_ptr(top_context_ptr, |scope, _host_ptr| {
        let _previous_child = crate::native_bridge::enter_active_child_window_scope(scope, None);
        let _previous_popup = crate::native_bridge::enter_top_level_lightweight_popup_scope(scope);
        Ok(())
    })
    .expect("ambient owner markers should clear");

    assert_eq!(result, "true|true");
    let owners = vm
        ._context_host
        .borrow()
        .message_port_execution_context_owners_for_test();
    assert_eq!(owners.len(), 2);
    assert!(
        owners.iter().all(|(_, owner, _)| *owner == popup_owner),
        "both MessagePorts must retain the constructor-entry popup realm"
    );
}

#[tokio::test]
async fn window_post_message_structured_clones_data_and_ports() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm =
        new_storage_page_task_executor_test_vm_with_loader("https://message-clone.test/", &loader);

    let result = vm
        .eval(
            r#"
(() => {
  globalThis.__messageEvents = [];
  const original = [];
  const payload = [original, original];
  const channel = new MessageChannel();
  onmessage = event => {
    __messageEvents.push({
      sharedReference: event.data[0] === event.data[1],
      notOriginal: event.data[0] !== original,
      portCount: event.ports.length,
      portType: Object.prototype.toString.call(event.ports[0])
    });
  };
  postMessage(payload, "*", [channel.port1, channel.port2]);
  return __messageEvents.length;
})()
"#,
        )
        .expect("window postMessage clone setup should evaluate");

    assert_eq!(result, "0");
    let _ = vm
        .run_one_oldest_ready_page_task_executor_turn(&loader)
        .await
        .expect("wait driver should drain cloned window message");
    assert_eq!(
        vm.eval("JSON.stringify(__messageEvents)")
            .expect("cloned window message should evaluate"),
        r#"[{"sharedReference":true,"notOriginal":true,"portCount":2,"portType":"[object MessagePort]"}]"#
    );
}

#[tokio::test]
async fn window_post_message_options_transfer_list_transfers_ports() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://message-options-transfer.test/",
        &loader,
    );

    let result = vm
        .eval(
            r#"
(() => {
  globalThis.__messageEvents = [];
  const original = [];
  const payload = [original, original];
  const channel = new MessageChannel();
  onmessage = event => {
    __messageEvents.push({
      sharedReference: event.data[0] === event.data[1],
      notOriginal: event.data[0] !== original,
      portCount: event.ports.length,
      portType: Object.prototype.toString.call(event.ports[0])
    });
  };
  postMessage(payload, {targetOrigin: "*", transfer: [channel.port1, channel.port2]});
  return String(__messageEvents.length);
})()
"#,
        )
        .expect("window postMessage options transfer setup should evaluate");

    assert_eq!(result, "0");
    let _ = vm
        .run_one_oldest_ready_page_task_executor_turn(&loader)
        .await
        .expect("wait driver should drain options-transfer window message");
    assert_eq!(
        vm.eval("JSON.stringify(__messageEvents)")
            .expect("options-transfer window message should evaluate"),
        r#"[{"sharedReference":true,"notOriginal":true,"portCount":2,"portType":"[object MessagePort]"}]"#
    );
}

#[tokio::test]
async fn message_port_dispatch_uses_lightweight_popup_owner_scope() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://message-port-popup-owner.test/",
        &loader,
    );

    let setup = vm
        .eval(
            r#"
(() => {
  globalThis.__messagePortPopupOwnerMessages = [];
  onmessage = event => {
    __messagePortPopupOwnerMessages.push("window:" + event.data + ":" + event.origin);
  };

  const popup = open("https://message-port-popup-child.test/page.html");
  popup.onmessage = event => {
    if (event.data !== "setup") {
      return;
    }
    const channel = new MessageChannel();
    channel.port2.onmessage = () => {
      event.source.postMessage("popup-port-handler-ran", event.origin);
    };
    channel.port1.postMessage("start");
  };
  popup.postMessage("setup", "*");
  return "scheduled";
})()
"#,
        )
        .expect("popup-owned MessagePort setup should evaluate");
    assert_eq!(setup, "scheduled");

    for _ in 0..12 {
        if vm
            .eval(
                r#"String(globalThis.__messagePortPopupOwnerMessages.some(
  message => message.startsWith("window:popup-port-handler-ran:")
))"#,
            )
            .expect("popup-owned MessagePort completion should evaluate")
            == "true"
        {
            break;
        }
        let _ = vm
            .run_one_oldest_ready_page_task_executor_turn(&loader)
            .await
            .expect("wait driver should advance popup-owned MessagePort");
    }

    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__messagePortPopupOwnerMessages)")
            .expect("popup-owned MessagePort messages should evaluate"),
        r#"["window:popup-port-handler-ran:https://message-port-popup-child.test"]"#
    );
}

#[tokio::test]
async fn window_message_handler_broadcast_channel_stays_in_lightweight_popup_owner() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_broadcast_channel_page_test_vm_with_loader(
        "https://window-message-popup-broadcast-channel-owner.test/",
        &loader,
    );

    let setup = vm
        .eval(
            r#"
(() => {
  globalThis.__windowMessagePopupBroadcastChannelMessages = [];
  const topChannel = new BroadcastChannel("window-message-popup-broadcast-channel-owner");
  topChannel.onmessage = event => {
    __windowMessagePopupBroadcastChannelMessages.push("top-bc:" + event.data + ":" + event.origin);
  };
  onmessage = event => {
    __windowMessagePopupBroadcastChannelMessages.push("window:" + event.data + ":" + event.origin);
  };

  const popup = open("https://window-message-popup-broadcast-channel-child.test/page.html");
  popup.onmessage = event => {
    if (event.data !== "probe") {
      return;
    }
    const popupChannel = new BroadcastChannel("window-message-popup-broadcast-channel-owner");
    popupChannel.postMessage("from-popup-window-message");
    event.source.postMessage("done", event.origin);
  };
  popup.postMessage("probe", "*");
  return "scheduled";
})()
"#,
        )
        .expect("popup window-message BroadcastChannel owner workflow should schedule");
    assert_eq!(setup, "scheduled");

    for _ in 0..12 {
        if vm
            .eval(
                r#"String(globalThis.__windowMessagePopupBroadcastChannelMessages.some(
  message => message.startsWith("window:")
))"#,
            )
            .expect("popup window-message BroadcastChannel completion should evaluate")
            == "true"
        {
            break;
        }
        let outcome = vm
            .run_one_window_message_executor_turn(&loader)
            .await
            .expect("typed popup Window.postMessage turn should apply");
        assert!(
            outcome,
            "popup window-message workflow should retain a scheduler-visible task"
        );
    }

    vm.apply_pending_broadcast_channel_delivery_tasks(&loader, 4)
        .await
        .expect("any admitted BroadcastChannel executor tasks should apply");

    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__windowMessagePopupBroadcastChannelMessages)")
            .expect("popup window-message BroadcastChannel messages should evaluate"),
        r#"["window:done:https://window-message-popup-broadcast-channel-child.test"]"#
    );
}

#[test]
fn closed_message_ports_preserve_transfer_identity_and_clone_aliases() {
    let mut vm = new_storage_test_vm("https://closed-port-clone.test/");
    let registry = vm._context_host.borrow().message_port_registry();
    let result = vm.eval(r#"
(() => {
  const first = new MessageChannel(), second = new MessageChannel();
  first.port2.close(); second.port2.close();
  let duplicate;
  try { structuredClone(0, {transfer:[first.port2, first.port2]}); }
  catch (error) { duplicate = error.name; }
  const result = structuredClone([first.port2, first.port2, second.port2], {
    transfer:[first.port2, second.port2]
  });
  const aliases = result[0] === result[1] && result[0] !== result[2];
  const distinct = result[0] !== first.port2 && result[2] !== second.port2;
  let port = result[0], neutered = 0;
  for (let count = 0; count < 4; count++) {
    const original = port;
    const copy = structuredClone([original, original], {transfer:[original]});
    if (copy[0] !== copy[1] || copy[0] === original) throw new Error('lost clone identity');
    original.close();
    try { structuredClone(original, {transfer:[original]}); }
    catch (error) { if (error.name === 'DataCloneError') neutered++; }
    port = copy[0];
  }
  for (const item of [first.port1, first.port2, second.port1, second.port2, port, result[2]]) item.close();
  return JSON.stringify({duplicate, aliases, distinct, neutered});
})()
"#).expect("closed ports should remain transferable");
    assert_eq!(
        result,
        r#"{"duplicate":"DataCloneError","aliases":true,"distinct":true,"neutered":4}"#
    );
    assert_eq!(registry.endpoint_count(), 0);
}

#[test]
fn failed_closed_port_deserialization_releases_materialized_endpoints() {
    for message_event in [false, true] {
        let mut vm = new_storage_test_vm("https://closed-port-wire-failure.test/");
        let registry = vm._context_host.borrow().message_port_registry();
        vm.eval(
            r#"
const channel = new MessageChannel(); channel.port1.close(); channel.port2.close();
globalThis.closedWirePort = channel.port2;
globalThis.closedWirePayload = [closedWirePort, 7];
"#,
        )
        .expect("closed clone source");
        assert_eq!(registry.endpoint_count(), 0);
        vm.with_default_context_scope_for_test(|scope, _| {
            let global = scope.get_current_context().global(scope);
            let port = global
                .get(scope, crate::util::v8str(scope, "closedWirePort").into())
                .expect("source port");
            let port = v8::Local::<v8::Object>::try_from(port).expect("port object");
            let value = global
                .get(scope, crate::util::v8str(scope, "closedWirePayload").into())
                .expect("clone source");
            let transfers = crate::structured_clone::WireTransfers {
                entries: &[crate::structured_clone::WireTransfer::MessagePort(port)],
            };
            let mut payload =
                crate::structured_clone::serialize_for_wire_for_runtime_with_transfers(
                    scope, value, &transfers,
                )
                .expect("closed-port wire payload");
            assert!(payload.base.wire_bytes.pop().is_some());
            let try_catch = std::pin::pin!(v8::TryCatch::new(scope));
            let scope = &mut try_catch.init();
            let failed = if message_event {
                crate::structured_clone::deserialize_message_event_from_wire(scope, &payload)
                    .is_none()
            } else {
                crate::structured_clone::deserialize_from_wire(scope, &payload).is_none()
            };
            assert!(
                failed,
                "truncated array framing must fail after its host-object entry"
            );
            if scope.has_caught() {
                scope.reset();
            }
            Ok(())
        })
        .expect("failed clone should clean up native endpoints");
        assert_eq!(
            registry.endpoint_count(),
            0,
            "message_event={message_event}"
        );
    }
}

#[tokio::test]
async fn closed_window_message_ports_share_data_and_event_port_identity() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://closed-port-window.test/",
        &loader,
    );
    let registry = vm._context_host.borrow().message_port_registry();
    vm.eval(
        r#"
globalThis.closedPortResult = null;
const first = new MessageChannel(), second = new MessageChannel();
first.port1.close(); first.port2.close(); second.port1.close(); second.port2.close();
onmessage = event => {
  closedPortResult = [event.data[0] === event.data[1],
    event.data[0] === event.ports[0], event.data[2] === event.ports[1],
    event.ports[0] !== event.ports[1], event.ports.length];
  for (const port of event.ports) port.close();
};
postMessage([first.port2, first.port2, second.port2], '*', [first.port2, second.port2]);
"#,
    )
    .expect("closed Window message ports should prepare");
    for _ in 0..20 {
        if vm
            .eval("String(closedPortResult !== null)")
            .expect("delivery state")
            == "true"
        {
            break;
        }
        let _ = vm
            .run_one_oldest_ready_page_task_executor_turn(&loader)
            .await
            .expect("message turn");
    }
    assert_eq!(
        vm.eval("JSON.stringify(closedPortResult)")
            .expect("port identities"),
        "[true,true,true,true,2]"
    );
    assert_eq!(registry.endpoint_count(), 0);
}

#[tokio::test]
async fn transferred_closed_ports_discover_connection_errors_after_start() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://closed-port-start.test/",
        &loader,
    );
    let registry = vm._context_host.borrow().message_port_registry();
    let result = vm.eval(r#"
const source = new MessageChannel(); source.port1.close(); source.port2.close();
globalThis.closedReceiver = structuredClone(source.port2, {transfer:[source.port2]});
globalThis.closeEvents = 0; closedReceiver.onclose = () => closeEvents++;
globalThis.receiverError = () => {try {closedReceiver.postMessage(() => {}); return null;} catch (error) {return error.name;}};
const beforeStart = receiverError();
closedReceiver.start();
JSON.stringify([beforeStart, receiverError(), closeEvents]);
"#).expect("closed transfer connection should be reconstructed");
    assert_eq!(result, r#"["DataCloneError","DataCloneError",0]"#);
    for _ in 0..20 {
        if vm
            .eval("String(receiverError() === null)")
            .expect("connection state")
            == "true"
        {
            break;
        }
        let _ = vm
            .run_one_oldest_ready_page_task_executor_turn(&loader)
            .await
            .expect("connection-error turn");
    }
    assert_eq!(
        vm.eval(
            r#"
const copied = structuredClone(closedReceiver, {transfer:[closedReceiver]}); copied.close();
JSON.stringify([receiverError(), closeEvents]);
"#
        )
        .expect("closed receiver should transfer again"),
        "[null,0]"
    );
    assert_eq!(registry.endpoint_count(), 0);
}

#[tokio::test]
async fn message_port_peer_close_waits_for_receive_queue_activation() {
    for activation in ["channel.port1.start()", "channel.port1.onmessage = null"] {
        let loader =
            ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
        let mut vm = new_storage_page_task_executor_test_vm_with_loader(
            "https://port-close-activation.test/",
            &loader,
        );
        let registry = vm._context_host.borrow().message_port_registry();
        vm.eval(
            r#"
globalThis.portCloseEvents = [];
const channel = new MessageChannel();
channel.port1.onclose = event => portCloseEvents.push([event.type, event.isTrusted]);
channel.port2.close();
"#,
        )
        .expect("retain an unstarted peer close");
        for _ in 0..2 {
            vm.run_one_oldest_ready_page_task_executor_turn(&loader)
                .await
                .expect("unstarted close wake");
        }
        assert_eq!(
            vm.eval("JSON.stringify(portCloseEvents)").unwrap(),
            "[]",
            "{activation}"
        );
        vm.eval(activation).expect("activate the receiving queue");
        for _ in 0..8 {
            if vm.eval("String(portCloseEvents.length)").unwrap() == "1" {
                break;
            }
            vm.run_one_oldest_ready_page_task_executor_turn(&loader)
                .await
                .expect("deliver pending peer close");
        }
        assert_eq!(
            vm.eval("JSON.stringify(portCloseEvents)").unwrap(),
            r#"[["close",true]]"#,
            "{activation}"
        );
        vm.eval("channel.port1.close()")
            .expect("close remaining peer");
        assert_eq!(registry.endpoint_count(), 0);
    }
}

#[tokio::test]
async fn closing_and_transferring_a_port_cancels_later_callbacks() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://closed-port-backlog.test/",
        &loader,
    );
    let registry = vm._context_host.borrow().message_port_registry();
    vm.eval(
        r#"
globalThis.closedPortMessages = [];
const channel = new MessageChannel();
channel.port1.onmessage = event => {
  closedPortMessages.push(event.data);
  if (event.data === 1) {
    channel.port1.close();
    const moved = structuredClone(channel.port1, {transfer:[channel.port1]});
    moved.close();
  }
};
channel.port2.postMessage(1); channel.port2.postMessage(2);
"#,
    )
    .expect("port backlog should prepare");
    for _ in 0..20 {
        let _ = vm
            .run_one_oldest_ready_page_task_executor_turn(&loader)
            .await
            .expect("port delivery turn");
    }
    assert_eq!(
        vm.eval("JSON.stringify(closedPortMessages)")
            .expect("only the active callback should finish"),
        "[1]"
    );
    assert_eq!(registry.endpoint_count(), 1);
    vm.eval("channel.port2.close()").expect("close sender");
    assert_eq!(registry.endpoint_count(), 0);
}

#[tokio::test]
async fn queued_selectionchange_ignores_page_tampered_document_dispatch_event() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://selectionchange-dispatch-guard.test/",
        &loader,
    );

    let result = vm
        .eval(
            r#"
            (() => {
              const host = document.createElement("div");
              const text = document.createTextNode("abcd");
              host.appendChild(text);
              (document.body || document.documentElement || document).appendChild(host);
              globalThis.__selectionTamperedDispatch = "no";
              globalThis.__selectionChangeFired = "no";
              document.addEventListener("selectionchange", () => {
                globalThis.__selectionChangeFired = "yes";
              });
              document.dispatchEvent = () => {
                globalThis.__selectionTamperedDispatch = "yes";
                throw new Error("host must not call document.dispatchEvent");
              };
              getSelection().collapse(text, 1);
              return `${globalThis.__selectionTamperedDispatch}|${globalThis.__selectionChangeFired}|${getSelection().anchorOffset}`;
            })()
            "#,
        )
        .expect("queued selectionchange setup should evaluate");

    assert_eq!(result, "no|no|1");
    assert!(
        vm.run_one_oldest_ready_page_task_executor_turn(&loader)
            .await
            .expect("wait driver should advance queued selectionchange dispatch")
    );
    assert_eq!(
        vm.eval("`${globalThis.__selectionTamperedDispatch}|${globalThis.__selectionChangeFired}|${getSelection().anchorOffset}`")
            .expect("queued selectionchange dispatch result should evaluate"),
        "no|yes|1"
    );
}

#[tokio::test]
async fn selectionchange_mutation_inside_listener_queues_a_later_task() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://selectionchange-reentrant-task.test/",
        &loader,
    );

    let result = vm
        .eval(
            r#"
            (() => {
              const host = document.createElement("div");
              const text = document.createTextNode("abcd");
              host.appendChild(text);
              (document.body || document.documentElement || document).appendChild(host);
              const selection = getSelection();
              globalThis.__selectionReentrantCount = 0;
              globalThis.__selectionReentrantLog = [];
              document.addEventListener("selectionchange", () => {
                if (globalThis.__selectionReentrantCount === 0) {
                  selection.setPosition(text, 2);
                  selection.setPosition(text, 0);
                }
                globalThis.__selectionReentrantCount += 1;
                globalThis.__selectionReentrantLog.push(
                  `event:${globalThis.__selectionReentrantCount}:${selection.anchorOffset}`
                );
              });
              selection.setPosition(text, 1);
              return `${globalThis.__selectionReentrantLog.join("|")}|count:${globalThis.__selectionReentrantCount}`;
            })()
            "#,
        )
        .expect("reentrant selectionchange setup should evaluate");

    assert_eq!(result, "|count:0");
    assert!(
        vm.run_one_oldest_ready_page_task_executor_turn(&loader)
            .await
            .expect("wait driver should advance first selectionchange task")
    );
    assert_eq!(
        vm.eval("`${globalThis.__selectionReentrantLog.join('|')}|count:${globalThis.__selectionReentrantCount}`")
            .expect("first reentrant selectionchange result should evaluate"),
        "event:1:0|count:1"
    );
    assert!(
        vm.run_one_oldest_ready_page_task_executor_turn(&loader)
            .await
            .expect("wait driver should advance reentrant selectionchange task")
    );
    assert_eq!(
        vm.eval("`${globalThis.__selectionReentrantLog.join('|')}|count:${globalThis.__selectionReentrantCount}`")
            .expect("second reentrant selectionchange result should evaluate"),
        "event:1:0|event:2:0|count:2"
    );
}

#[tokio::test]
async fn selectionchange_without_document_listener_does_not_schedule_host_task() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://selectionchange-no-listener.test/",
        &loader,
    );

    let result = vm
        .eval(
            r#"
            (() => {
              const host = document.createElement("div");
              const text = document.createTextNode("abcd");
              host.appendChild(text);
              (document.body || document.documentElement || document).appendChild(host);
              getSelection().setBaseAndExtent(text, 0, text, 2);
              return `${getSelection().anchorOffset}|${getSelection().focusOffset}`;
            })()
            "#,
        )
        .expect("selection mutation without listeners should evaluate");

    assert_eq!(result, "0|2");
    assert!(
        !vm.run_one_user_interaction_executor_turn(&loader)
            .await
            .expect("exact UserInteraction source should remain empty"),
        "a selection mutation without a Document listener must not enqueue a selectionchange task"
    );
}

#[test]
fn window_selection_rejects_child_document_shadow_ranges() {
    let mut vm = new_storage_test_vm("https://selection-child-shadow-range.test/");

    let result = eval_with_layout_publications(
        &mut vm,
        r#"
            (function* () {
              const frame = document.createElement("iframe");
              (document.body || document.documentElement || document).appendChild(frame);
              const childDocument = frame.contentWindow.document;
              const parentSelection = window.getSelection();
              parentSelection.removeAllRanges();

              const host = childDocument.createElement("div");
              childDocument.body.appendChild(host);
              const shadow = host.attachShadow({ mode: "open" });
              const span = childDocument.createElement("span");
              span.textContent = "Some text";
              shadow.appendChild(span);
              const shadowRange = childDocument.createRange();
              shadowRange.setStart(span.firstChild, 0);
              shadowRange.setEnd(span.firstChild, 3);
              parentSelection.addRange(shadowRange);
              const shadowState = [
                parentSelection.rangeCount,
                parentSelection.toString()
              ].join(":");

              const slottedHost = childDocument.createElement("div");
              childDocument.body.appendChild(slottedHost);
              const slottedSpan = childDocument.createElement("span");
              slottedSpan.textContent = "More text";
              slottedSpan.slot = "span";
              slottedHost.appendChild(slottedSpan);
              const slottedShadow = slottedHost.attachShadow({ mode: "open" });
              slottedShadow.innerHTML = '<slot name="span"></slot>';
              const slottedRange = childDocument.createRange();
              slottedRange.setStart(slottedSpan.firstChild, 0);
              slottedRange.setEnd(slottedSpan.firstChild, 4);
              parentSelection.addRange(slottedRange);
              const slottedState = [
                parentSelection.rangeCount,
                parentSelection.toString()
              ].join(":");

              yield; // Publish this scene before reading its geometry.
const childSelection = frame.contentWindow.getSelection();
              childSelection.removeAllRanges();
              childSelection.addRange(shadowRange);
              const childState = [
                childSelection.rangeCount,
                childSelection.toString()
              ].join(":");

              return `${shadowState}|${slottedState}|${childState}`;
            })()
            "#,
    )
    .expect("window Selection should reject child document shadow ranges");

    assert_eq!(result, "0:|0:|1:Som");
}

#[test]
fn modal_dialog_selection_inertness_is_scoped_to_its_document() {
    let mut vm = new_storage_test_vm("https://selection-modal-document-scope.test/");

    let result = eval_with_layout_publications(
        &mut vm,
        r#"
            (function* () {
              const html = document.documentElement ||
                document.appendChild(document.createElement("html"));
              const body = document.body || html.appendChild(document.createElement("body"));
              body.textContent = "";
              const parentText = document.createElement("p");
              parentText.textContent = "parent outside";
              const parentDialog = document.createElement("dialog");
              parentDialog.textContent = "parent dialog";
              const frame = document.createElement("iframe");
              body.append(parentText, parentDialog, frame);

              const childDocument = frame.contentDocument;
              const childHtml = childDocument.documentElement ||
                childDocument.appendChild(childDocument.createElement("html"));
              const childBody = childDocument.body ||
                childHtml.appendChild(childDocument.createElement("body"));
              childBody.textContent = "";
              const childText = childDocument.createElement("p");
              childText.textContent = "child outside";
              const childDialog = childDocument.createElement("dialog");
              childDialog.textContent = "child dialog";
              childBody.append(childText, childDialog);

              const selectedText = (selection, root) => {
                selection.removeAllRanges();
                selection.selectAllChildren(root);
                return selection.toString();
              };
              const parentSelection = getSelection();
              const childSelection = frame.contentWindow.getSelection();

              parentDialog.showModal();
              yield; // Publish this scene before reading its geometry.
const parentWithParentModal = selectedText(parentSelection, body);
              const childWithParentModal = selectedText(childSelection, childBody);
              childSelection.removeAllRanges();
              const childCommandWithParentModal = childDocument.execCommand("selectAll");
              const childCommandTextWithParentModal = childSelection.toString();
              parentDialog.close();

              childDialog.showModal();
              yield; // Publish this scene before reading its geometry.
const parentWithChildModal = selectedText(parentSelection, body);
              const childWithChildModal = selectedText(childSelection, childBody);
              parentSelection.removeAllRanges();
              const parentCommandWithChildModal = document.execCommand("selectAll");
              const parentCommandTextWithChildModal = parentSelection.toString();

              return JSON.stringify({
                parentWithParentModal,
                childWithParentModal,
                childCommandWithParentModal,
                childCommandTextWithParentModal,
                parentWithChildModal,
                childWithChildModal,
                parentCommandWithChildModal,
                parentCommandTextWithChildModal
              });
            })()
            "#,
    )
    .expect("modal selection inertness should remain document-scoped");

    assert_eq!(
        result,
        r#"{"parentWithParentModal":"parent dialog","childWithParentModal":"child outside","childCommandWithParentModal":true,"childCommandTextWithParentModal":"child outside","parentWithChildModal":"parent outside","childWithChildModal":"child dialog","parentCommandWithChildModal":true,"parentCommandTextWithChildModal":"parent outside"}"#
    );
}

#[test]
fn report_error_uses_the_receiver_realm_without_observing_exception_getters() {
    let mut vm = new_storage_test_vm("https://report-error-receiver-realm.test/");

    vm.eval(
        r#"
        (() => {
          const frame = document.createElement("iframe");
          (document.body || document.documentElement || document).appendChild(frame);
          globalThis.__reportErrorRealmFrame = frame;
          return "ready";
        })()
        "#,
    )
    .expect("reportError receiver Realm setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();

    let result = vm
        .eval(
            r#"
            (() => {
              const child = globalThis.__reportErrorRealmFrame.contentWindow;
              const childEvents = [];
              let topEvents = 0;
              let getterCalls = 0;
              window.addEventListener("error", () => topEvents++);
              child.addEventListener("error", event => childEvents.push(event));

              const error = new TypeError("receiver failure");
              window.reportError.call(child, error);

              const opaqueReason = {};
              for (const name of ["name", "message", "fileName", "lineNumber", "columnNumber"]) {
                Object.defineProperty(opaqueReason, name, {
                  get() {
                    getterCalls++;
                    throw new Error(`unexpected ${name} getter`);
                  }
                });
              }
              window.reportError.call(child, opaqueReason);

              let missingArgumentError = null;
              try {
                window.reportError();
              } catch (exception) {
                missingArgumentError = exception.name;
              }

              globalThis.__reportErrorRealmFrame.remove();
              child.reportError("detached failure");
              const detachedCallCompleted = true;

              return JSON.stringify({
                topEvents,
                eventCount: childEvents.length,
                exactErrors: [childEvents[0].error === error, childEvents[1].error === opaqueReason],
                receiverRealm: childEvents.every(event => event instanceof child.ErrorEvent),
                messagesAreNonEmpty: childEvents.every(event => event.message.length > 0),
                getterCalls,
                missingArgumentError,
                detachedCallCompleted
              });
            })()
            "#,
        )
        .expect("cross-Realm reportError probe should evaluate");

    assert_eq!(
        result,
        r#"{"topEvents":0,"eventCount":2,"exactErrors":[true,true],"receiverRealm":true,"messagesAreNonEmpty":true,"getterCalls":0,"missingArgumentError":"TypeError","detachedCallCompleted":true}"#,
    );
}

#[test]
fn selection_range_membership_uses_native_document_relationships() {
    let mut vm = new_storage_test_vm("https://selection-native-membership.test/");
    assert_eq!(
        vm.eval(include_str!(
            "../../../../../tests/fixtures/selection-native-membership.js"
        ))
        .expect("selection membership should ignore author relationship properties"),
        ""
    );
}

#[test]
fn document_domain_setter_respects_the_original_hosts_public_suffix() {
    for (host, domain, allowed) in [
        ("www1.localhost", "localhost", false),
        ("localhost", "localhost", true),
        (
            "www1.web-platform.localhost",
            "web-platform.localhost",
            true,
        ),
        ("www.example.compute.amazonaws.com", "amazonaws.com", false),
        (
            "www.example.compute.amazonaws.com",
            "example.compute.amazonaws.com",
            false,
        ),
        ("test.amazonaws.com", "amazonaws.com", true),
        ("www.city.kawasaki.jp", "city.kawasaki.jp", true),
    ] {
        let mut vm = new_storage_test_vm(&format!("https://{host}/path"));
        let result = vm
            .eval(&format!(
                r#"((value) => {{
                const before = document.domain;
                let outcome;
                try {{ document.domain = value; outcome = "accepted"; }}
                catch (error) {{
                    outcome = `${{error.name}}:${{error instanceof DOMException}}:${{error.code}}`;
                }}
                return JSON.stringify([before, outcome, document.domain]);
            }})({})"#,
                serde_json::to_string(domain).unwrap(),
            ))
            .expect("document.domain boundary probe should evaluate");
        assert_eq!(
            result,
            serde_json::json!([
                host,
                if allowed {
                    "accepted"
                } else {
                    "SecurityError:true:18"
                },
                if allowed { domain } else { host },
            ])
            .to_string(),
            "{host} -> {domain}"
        );
    }
}
