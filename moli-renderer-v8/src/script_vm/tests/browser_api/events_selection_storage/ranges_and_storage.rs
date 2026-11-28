use super::*;

#[test]
fn selection_prototype_methods_are_declared_operations() {
    let mut vm = new_storage_test_vm("https://selection-prototype-methods.test/");

    let result = eval_with_layout_publications(
        &mut vm,
        r#"
            (function* () {
              const methods = [
                ["getRangeAt", 1],
                ["addRange", 1],
                ["removeRange", 1],
                ["removeAllRanges", 0],
                ["empty", 0],
                ["collapse", 1],
                ["setPosition", 1],
                ["collapseToStart", 0],
                ["collapseToEnd", 0],
                ["extend", 1],
                ["selectAllChildren", 1],
                ["setBaseAndExtent", 4],
                ["containsNode", 1],
                ["deleteFromDocument", 0],
                ["modify", 0],
                ["toString", 0]
              ];
              const accessors = [
                "anchorNode",
                "anchorOffset",
                "focusNode",
                "focusOffset",
                "isCollapsed",
                "rangeCount",
                "type",
                "direction"
              ];
              const stringify = (value) =>
                value === undefined ? "undefined" : String(value);
              const selection = getSelection();
              const descriptors = methods.map(([name, length]) => {
                const descriptor = Object.getOwnPropertyDescriptor(Selection.prototype, name);
                return [
                  name,
                  !!descriptor,
                  typeof descriptor?.value,
                  descriptor?.value?.name,
                  descriptor?.value?.length,
                  descriptor?.enumerable,
                  descriptor?.writable,
                  descriptor?.configurable,
                  Object.hasOwn(selection, name),
                  descriptor?.value === selection[name],
                  descriptor?.value?.length === length
                ].join(":");
              });
              const accessorDescriptors = accessors.map((name) => {
                const descriptor = Object.getOwnPropertyDescriptor(Selection.prototype, name);
                return [
                  name,
                  !!descriptor,
                  typeof descriptor?.get,
                  descriptor?.get?.name,
                  descriptor?.get?.length,
                  typeof descriptor?.set,
                  descriptor?.enumerable,
                  descriptor?.configurable,
                  Object.hasOwn(selection, name)
                ].join(":");
              });
              const enumerableMethods = Object.keys(Selection.prototype)
                .filter((name) => methods.some(([method]) => method === name))
                .join(",");
              const enumerableAccessors = Object.keys(Selection.prototype)
                .filter((name) => accessors.includes(name))
                .join(",");

              const host = document.createElement("div");
              const text = document.createTextNode("abcdef");
              host.appendChild(text);
              let parent = document.body || document.documentElement;
              if (!parent) {
                parent = document.createElement("html");
                document.appendChild(parent);
              }
              parent.appendChild(host);
              const range = document.createRange();
              range.setStart(text, 1);
              range.setEnd(text, 4);
              selection.removeAllRanges();
              selection.addRange(range);
              const ownSlots = Object.getOwnPropertyNames(selection)
                .filter((name) => name.startsWith("__moliSelection"))
                .sort();
              for (const slot of [
                "__moliSelectionRange",
                "__moliSelectionAnchorNode",
                "__moliSelectionAnchorOffset",
                "__moliSelectionFocusNode",
                "__moliSelectionFocusOffset",
                "__moliSelectionDirection"
              ]) {
                Selection.prototype[slot] = "prototype-spoof";
                selection[slot] = "own-spoof";
              }
              yield; // Publish this scene before reading its geometry.
const behavior = [
                selection.getRangeAt(0) === range,
                selection.toString(),
                selection.containsNode(text, true),
                selection.rangeCount
              ].join(":");
              const attributeValues = [
                selection.anchorNode === text,
                selection.anchorOffset,
                selection.focusNode === text,
                selection.focusOffset,
                selection.isCollapsed,
                selection.rangeCount,
                selection.type,
                selection.direction
              ].join(":");
              const fake = Object.create(Selection.prototype);
              const fakeValues = [
                fake.anchorNode,
                fake.anchorOffset,
                fake.focusNode,
                fake.focusOffset,
                fake.isCollapsed,
                fake.rangeCount,
                fake.type,
                fake.direction
              ].map(stringify).join(":");
              selection.empty();
              return JSON.stringify({
                descriptors,
                accessorDescriptors,
                enumerableMethods,
                enumerableAccessors,
                behavior,
                attributeValues,
                fakeValues,
                ownSlots,
                afterEmpty: [
                  selection.rangeCount,
                  selection.anchorNode === null,
                  selection.focusNode === null
                ].join(":")
              });
            })()
            "#,
    )
    .expect("Selection prototype method descriptor probe should evaluate");

    assert_eq!(
        result,
        r#"{"descriptors":["getRangeAt:true:function:getRangeAt:1:true:true:true:false:true:true","addRange:true:function:addRange:1:true:true:true:false:true:true","removeRange:true:function:removeRange:1:true:true:true:false:true:true","removeAllRanges:true:function:removeAllRanges:0:true:true:true:false:true:true","empty:true:function:empty:0:true:true:true:false:true:true","collapse:true:function:collapse:1:true:true:true:false:true:true","setPosition:true:function:setPosition:1:true:true:true:false:true:true","collapseToStart:true:function:collapseToStart:0:true:true:true:false:true:true","collapseToEnd:true:function:collapseToEnd:0:true:true:true:false:true:true","extend:true:function:extend:1:true:true:true:false:true:true","selectAllChildren:true:function:selectAllChildren:1:true:true:true:false:true:true","setBaseAndExtent:true:function:setBaseAndExtent:4:true:true:true:false:true:true","containsNode:true:function:containsNode:1:true:true:true:false:true:true","deleteFromDocument:true:function:deleteFromDocument:0:true:true:true:false:true:true","modify:true:function:modify:0:true:true:true:false:true:true","toString:true:function:toString:0:true:true:true:false:true:true"],"accessorDescriptors":["anchorNode:true:function:get anchorNode:0:undefined:true:true:false","anchorOffset:true:function:get anchorOffset:0:undefined:true:true:false","focusNode:true:function:get focusNode:0:undefined:true:true:false","focusOffset:true:function:get focusOffset:0:undefined:true:true:false","isCollapsed:true:function:get isCollapsed:0:undefined:true:true:false","rangeCount:true:function:get rangeCount:0:undefined:true:true:false","type:true:function:get type:0:undefined:true:true:false","direction:true:function:get direction:0:undefined:true:true:false"],"enumerableMethods":"getRangeAt,addRange,removeRange,removeAllRanges,empty,collapse,setPosition,collapseToStart,collapseToEnd,extend,selectAllChildren,setBaseAndExtent,containsNode,deleteFromDocument,modify,toString","enumerableAccessors":"anchorNode,anchorOffset,focusNode,focusOffset,isCollapsed,rangeCount,type,direction","behavior":"true:bcd:true:1","attributeValues":"true:1:true:4:false:1:Range:forward","fakeValues":"null:0:null:0:true:0:None:undefined","ownSlots":[],"afterEmpty":"0:true:true"}"#
    );
}

#[tokio::test]
async fn selectionchange_is_queued_and_coalesced_per_task() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://selectionchange-coalesce.test/",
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
              globalThis.__selectionChangeLog = [];
              globalThis.__selectionChangeCount = 0;
              document.addEventListener("selectionchange", () => {
                globalThis.__selectionChangeCount += 1;
                globalThis.__selectionChangeLog.push(
                  `event:${globalThis.__selectionChangeCount}:${selection.anchorOffset}:${selection.focusOffset}`
                );
              });
              selection.collapse(text, 1);
              globalThis.__selectionChangeLog.push(`after-collapse:${globalThis.__selectionChangeCount}`);
              selection.extend(text, 2);
              globalThis.__selectionChangeLog.push(`after-extend:${globalThis.__selectionChangeCount}`);
              return `${globalThis.__selectionChangeLog.join("|")}|count:${globalThis.__selectionChangeCount}`;
            })()
            "#,
        )
        .expect("selectionchange setup should evaluate");

    assert_eq!(
        result, "after-collapse:0|after-extend:0|count:0",
        "selectionchange must not fire synchronously"
    );

    assert!(
        vm.run_one_oldest_ready_page_task_executor_turn(&loader)
            .await
            .expect("wait driver should advance queued selectionchange task")
    );
    assert_eq!(
        vm.eval("`${globalThis.__selectionChangeLog.join('|')}|count:${globalThis.__selectionChangeCount}`")
            .expect("selectionchange task result should evaluate"),
        "after-collapse:0|after-extend:0|event:1:1:2|count:1"
    );
}

#[tokio::test]
async fn storage_mutations_queue_events_to_child_window_body_handler() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://storage-events.test/page",
        &loader,
    );

    vm.eval(
        r#"
(() => {
  localStorage.clear();
  globalThis.__storageEvents = [];
  const frame = document.createElement('iframe');
  frame.srcdoc = `<body onstorage="
    parent.__storageEvents.push({
      key: event.key,
      oldValue: event.oldValue,
      newValue: event.newValue,
      url: event.url,
      storageArea: event.storageArea === localStorage,
      instance: event instanceof StorageEvent,
      tag: Object.prototype.toString.call(event)
    });
  "></body>`;
  (document.body || document.documentElement || document).appendChild(frame);
  return 'ready';
})()
"#,
    )
    .expect("storage child event setup should evaluate");
    drain_pending_page_child_frame_work_for_test(&mut vm).await;

    assert_eq!(
        vm.eval("localStorage.setItem('k', 'v'); __storageEvents.length")
            .expect("storage mutation should evaluate"),
        "0",
        "storage events must be queued instead of dispatched synchronously"
    );

    assert!(
        vm.run_one_dom_manipulation_task_executor_turn(
            PageDomManipulationTestFamily::StorageEvent,
            &loader,
        )
        .await
        .expect("selected dispatcher should advance queued storage event")
    );
    assert_eq!(
        vm.eval("JSON.stringify(__storageEvents)")
            .expect("storage event result should evaluate"),
        r#"[{"key":"k","oldValue":null,"newValue":"v","url":"https://storage-events.test/page","storageArea":true,"instance":true,"tag":"[object StorageEvent]"}]"#
    );

    vm.eval("localStorage.setItem('k', 'v')")
        .expect("same-value storage mutation should evaluate");
    assert!(
        !vm.run_one_dom_manipulation_task_executor_turn(
            PageDomManipulationTestFamily::StorageEvent,
            &loader,
        )
        .await
        .expect("selected dispatcher should observe no same-value storage event")
    );
    assert_eq!(
        vm.eval("__storageEvents.length")
            .expect("same-value storage event count should evaluate"),
        "1"
    );
}

#[tokio::test]
async fn queued_storage_event_init_object_ignores_object_prototype_setters() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://storage-event-init-data-property.test/page",
        &loader,
    );

    vm.eval(
        r#"
(() => {
  localStorage.clear();
  globalThis.__storageEvents = [];
  globalThis.__storageInitSetterHits = [];
  globalThis.__captureStorageInitSetters = false;
  for (const name of ["key", "oldValue", "newValue", "url", "storageArea"]) {
    Object.defineProperty(Object.prototype, name, {
      configurable: true,
      get() { return undefined; },
      set(value) {
        if (globalThis.__captureStorageInitSetters) {
          const receiverKind = this instanceof StorageEvent ? "event" : "plain";
          globalThis.__storageInitSetterHits.push(`${receiverKind}:${name}`);
        }
        Object.defineProperty(this, name, {
          configurable: true,
          enumerable: true,
          writable: true,
          value
        });
      }
    });
  }
  const frame = document.createElement('iframe');
  frame.srcdoc = `<body onstorage="
    parent.__storageEvents.push({
      key: event.key,
      oldValue: event.oldValue,
      newValue: event.newValue,
      url: event.url,
      storageArea: event.storageArea === localStorage,
      instance: event instanceof StorageEvent
    });
  "></body>`;
  (document.body || document.documentElement || document).appendChild(frame);
  return 'ready';
})()
"#,
    )
    .expect("storage event init data-property setup should evaluate");
    drain_pending_page_child_frame_work_for_test(&mut vm).await;

    assert_eq!(
        vm.eval(
            r#"
(() => {
  globalThis.__captureStorageInitSetters = true;
  localStorage.setItem("__storage-init-key", "__storage-init-value");
  return __storageEvents.length;
})()
"#
        )
        .expect("storage mutation with Object.prototype setters should evaluate"),
        "0",
        "storage events must remain queued"
    );

    assert!(
        vm.run_one_dom_manipulation_task_executor_turn(
            PageDomManipulationTestFamily::StorageEvent,
            &loader,
        )
        .await
        .expect("selected dispatcher should advance queued storage event")
    );

    assert_eq!(
        vm.eval(
            r#"
(() => {
  globalThis.__captureStorageInitSetters = false;
  return JSON.stringify({
    events: globalThis.__storageEvents,
    plainSetterHits: globalThis.__storageInitSetterHits.filter(hit => hit.startsWith("plain:"))
  });
})()
"#
        )
        .expect("storage event init data-property result should evaluate"),
        r#"{"events":[{"key":"__storage-init-key","oldValue":null,"newValue":"__storage-init-value","url":"https://storage-event-init-data-property.test/page","storageArea":true,"instance":true}],"plainSetterHits":[]}"#
    );
}

#[tokio::test]
async fn storage_event_promise_continuation_after_child_dispatch_keeps_top_scope() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://storage-event-continuation.test/page",
        &loader,
    );

    vm.eval(
        r#"
(() => {
  sessionStorage.clear();
  globalThis.__storageContinuationDone = false;
  globalThis.__storageContinuationLog = [];
  const frame = document.createElement("iframe");
  (document.body || document.documentElement || document).appendChild(frame);
  globalThis.__storageContinuationFrame = frame;
  return "queued";
})()
"#,
    )
    .expect("storage continuation frame setup should evaluate");
    drain_pending_page_child_frame_work_for_test(&mut vm).await;

    vm.eval(
        r#"
(() => {
  const frame = __storageContinuationFrame;
  const record = event => [
    event.key,
    event.oldValue,
    event.newValue,
    event.storageArea === frame.contentWindow.sessionStorage
  ].join(":");
  const waitForStorage = () => new Promise(resolve => {
    const listener = event => {
      frame.contentWindow.removeEventListener("storage", listener);
      resolve(event);
    };
    frame.contentWindow.addEventListener("storage", listener);
  });

  waitForStorage()
    .then(event => {
      __storageContinuationLog.push(record(event));
      return waitForStorage();
    })
    .then(event => {
      __storageContinuationLog.push(record(event));
      const next = waitForStorage().then(event => {
        __storageContinuationLog.push(record(event));
      });
      sessionStorage.removeItem("missing-continuation-key");
      sessionStorage.setItem("continuation-second", "foo");
      return next;
    })
    .then(
      () => { __storageContinuationDone = true; },
      error => { __storageContinuationDone = "error:" + (error && error.name); }
    );

  sessionStorage.setItem("continuation-first", "foo");
  sessionStorage.setItem("continuation-first", "foo");
  sessionStorage.setItem("continuation-first", "bar");
  return "started";
})()
"#,
    )
    .expect("storage continuation promise chain should evaluate");

    for _ in 0..8 {
        if vm
            .eval("String(globalThis.__storageContinuationDone === true)")
            .expect("storage continuation done flag should evaluate")
            == "true"
        {
            break;
        }
        let _ = vm
            .run_one_dom_manipulation_task_executor_turn(
                PageDomManipulationTestFamily::StorageEvent,
                &loader,
            )
            .await
            .expect("storage continuation selected dispatcher should advance");
    }

    assert_eq!(
        vm.eval(
            r#"JSON.stringify({
  done: globalThis.__storageContinuationDone,
  log: globalThis.__storageContinuationLog
})"#
        )
        .expect("storage continuation log should evaluate"),
        r#"{"done":true,"log":["continuation-first::foo:true","continuation-first:foo:bar:true","continuation-second::foo:true"]}"#
    );
}

#[tokio::test]
async fn child_message_handler_can_reply_through_event_source_origin() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://child-message-source-origin.test/page",
        &loader,
    );

    vm.eval(
        r#"
(() => {
  globalThis.__sourceOriginReplies = [];
  addEventListener("message", event => {
    __sourceOriginReplies.push(String(event.data));
  });
  const frame = document.createElement("iframe");
  frame.srcdoc = `<script>
    addEventListener("message", event => {
      event.source.postMessage("reply:" + event.origin + ":" + event.source.origin, event.source.origin);
    });
  <\/script>`;
  (document.body || document.documentElement || document).appendChild(frame);
  globalThis.__sourceOriginFrame = frame;
  return "queued";
})()
"#,
    )
    .expect("source-origin frame setup should evaluate");
    vm.drain_ready_page_task_executor_turns_for_setup(&loader, 128)
        .await
        .expect("child setup should use the selected-task dispatcher");

    vm.eval(
        r#"
__sourceOriginFrame.contentWindow.postMessage(
  { command: "create ID" },
  __sourceOriginFrame.origin
);
"#,
    )
    .expect("source-origin postMessage should evaluate");

    for _ in 0..6 {
        if vm
            .eval("__sourceOriginReplies.length")
            .expect("source-origin reply length should evaluate")
            == "1"
        {
            break;
        }
        let _ = vm
            .run_one_oldest_ready_page_task_executor_turn(&loader)
            .await
            .expect("source-origin wait driver should advance");
    }

    assert_eq!(
        vm.eval("__sourceOriginReplies.join('|')")
            .expect("source-origin reply should evaluate"),
        "reply:https://child-message-source-origin.test:https://child-message-source-origin.test"
    );
}

#[tokio::test]
async fn http_child_load_message_roundtrip_accepts_frame_origin_default() {
    let (child_url, server) = spawn_wpt_style_web_storage_message_child_server().await;
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let document_url = Url::parse(&child_url)
        .expect("child url")
        .join("/page.html")
        .expect("document url");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(document_url.as_str(), &loader);
    let child_url_literal = serde_json::to_string(&child_url).expect("child url should serialize");

    vm.eval(&format!(
        r#"
(() => {{
  globalThis.__wptStyleRoundtrips = [];
  addEventListener("message", event => {{
    __wptStyleRoundtrips.push(JSON.stringify(event.data));
  }});
  const frame = document.createElement("iframe");
  frame.src = {child_url_literal};
  (document.body || document.documentElement || document).appendChild(frame);
  frame.addEventListener("load", () => {{
    frame.contentWindow.postMessage({{ command: "create ID", key: "userID" }}, frame.origin);
  }}, {{ once: true }});
  return "queued";
}})()
"#
    ))
    .expect("WPT-style child message setup should evaluate");
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "__wptStyleRoundtrips.length",
        "1",
        "WPT-style child message roundtrip",
    )
    .await;

    assert_eq!(
        vm.eval("__wptStyleRoundtrips.join('|')")
            .expect("WPT-style roundtrip should evaluate"),
        r#"{"message":"ID created","userID":"created"}"#
    );
    let requests = server.await.expect("WPT-style child server should finish");
    assert_eq!(requests.len(), 1);
}

#[tokio::test]
async fn http_child_message_sent_before_navigation_commit_reaches_loaded_child() {
    let (child_url, server) = spawn_pending_child_message_server().await;
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let document_url = Url::parse(&child_url)
        .expect("child url")
        .join("/page.html")
        .expect("document url");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(document_url.as_str(), &loader);
    let child_url_literal = serde_json::to_string(&child_url).expect("child url should serialize");

    vm.eval(&format!(
        r#"
(() => {{
  globalThis.__pendingChildMessages = [];
  addEventListener("message", event => {{
    __pendingChildMessages.push(String(event.data));
  }});
  const frame = document.createElement("iframe");
  frame.src = {child_url_literal};
  (document.body || document.documentElement || document).appendChild(frame);
  frame.contentWindow.postMessage({{ type: "getmessages" }}, "*");
  return "queued";
}})()
"#
    ))
    .expect("pending child message setup should evaluate");
    vm.drain_ready_child_frame_task_executor_turns_for_setup(&loader, 128)
        .await
        .expect("pre-commit child setup should use only child selected tasks");
    wait_for_one_page_resource_completion_executor_test_turn(
        &mut vm,
        "pending-message child document completion",
    )
    .await;
    vm.drain_ready_child_frame_task_executor_turns_for_setup(&loader, 128)
        .await
        .expect("loaded child setup should use only child selected tasks");
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "__pendingChildMessages.length",
        "1",
        "message queued before child navigation commit",
    )
    .await;

    assert_eq!(
        vm.eval("__pendingChildMessages.join('|')")
            .expect("pending child message should evaluate"),
        "child:object:true"
    );
    let requests = server.await.expect("pending child server should finish");
    assert_eq!(requests.len(), 1);
}

#[tokio::test]
async fn captured_cross_origin_content_window_matches_message_source_after_child_navigation() {
    let (child_url, server) = spawn_pending_child_message_server().await;
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let child_url_parsed = Url::parse(&child_url).expect("child url");
    let document_url = format!(
        "http://localhost:{}/parent.html",
        child_url_parsed
            .port()
            .expect("child url should carry a port")
    );
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(&document_url, &loader);
    let child_url_literal = serde_json::to_string(&child_url).expect("child url should serialize");

    vm.eval(&format!(
        r#"
(() => {{
  globalThis.__capturedWindowMessages = [];
  const frame = document.createElement("iframe");
  frame.src = {child_url_literal};
  (document.body || document.documentElement || document).appendChild(frame);
  const captured = frame.contentWindow;
  globalThis.__capturedCrossOriginWindow = captured;
  addEventListener("message", event => {{
    __capturedWindowMessages.push({{
      data: String(event.data),
      sourceIsCaptured: event.source === captured,
      sourceIsCurrent: event.source === frame.contentWindow,
      currentIsCaptured: frame.contentWindow === captured,
      sourceIsTop: event.source === globalThis,
      sourceIsNull: event.source === null
    }});
  }});
  return "queued";
}})()
"#
    ))
    .expect("captured contentWindow message setup should evaluate");
    vm.drain_ready_child_frame_task_executor_turns_for_setup(&loader, 128)
        .await
        .expect("captured-window child setup should use only child selected tasks");
    wait_for_one_page_resource_completion_executor_test_turn(
        &mut vm,
        "captured-window child document completion",
    )
    .await;
    vm.drain_ready_child_frame_task_executor_turns_for_setup(&loader, 128)
        .await
        .expect("captured-window loaded child should use only child selected tasks");
    assert_eq!(
        vm.eval("__capturedCrossOriginWindow === document.querySelector('iframe').contentWindow")
            .expect("captured WindowProxy identity should evaluate after navigation"),
        "true"
    );
    vm.eval("__capturedCrossOriginWindow.postMessage({ type: 'getmessages' }, '*')")
        .expect("captured WindowProxy should post to the replacement LocalWindow");

    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "__capturedWindowMessages.length",
        "1",
        "captured WindowProxy message roundtrip",
    )
    .await;

    assert_eq!(
        vm.eval("JSON.stringify(__capturedWindowMessages)")
            .expect("captured-window message should evaluate"),
        r#"[{"data":"child:object:true","sourceIsCaptured":true,"sourceIsCurrent":true,"currentIsCaptured":true,"sourceIsTop":false,"sourceIsNull":false}]"#
    );
    let requests = server.await.expect("captured child server should finish");
    assert_eq!(requests.len(), 1);
}

#[tokio::test]
async fn captured_cross_origin_content_window_keeps_safe_surface_during_realm_gap() {
    let (child_url, server) = spawn_pending_child_message_server().await;
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let child_url_parsed = Url::parse(&child_url).expect("child url");
    let document_url = format!(
        "http://localhost:{}/parent.html",
        child_url_parsed
            .port()
            .expect("child url should carry a port")
    );
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(&document_url, &loader);
    let child_url_literal = serde_json::to_string(&child_url).expect("child url should serialize");

    vm.eval(&format!(
        r#"
(() => {{
  const frame = document.createElement("iframe");
  frame.src = {child_url_literal};
  (document.body || document.documentElement || document).appendChild(frame);
  globalThis.__realmGapFrame = frame;
  globalThis.__realmGapWindow = frame.contentWindow;
  return "queued";
}})()
"#
    ))
    .expect("realm-gap child setup should evaluate");
    vm.drain_ready_child_frame_task_executor_turns_for_setup(&loader, 128)
        .await
        .expect("realm-gap child setup should use only child selected tasks");
    wait_for_one_page_resource_completion_executor_test_turn(
        &mut vm,
        "realm-gap child document completion",
    )
    .await;
    vm.drain_ready_child_frame_task_executor_turns_for_setup(&loader, 128)
        .await
        .expect("realm-gap loaded child should use only child selected tasks");

    let child_handle = {
        let host = vm._context_host.borrow();
        let handles = host.child_browsing_context_handles_in_document_order();
        assert_eq!(handles.len(), 1, "realm-gap fixture should have one child");
        handles[0]
    };
    vm.retire_child_frame_realm_for_test(child_handle);

    let result = vm
        .eval(
            r#"
(() => {
  const probe = callback => {
    try {
      return callback();
    } catch (error) {
      return `${error && error.name}:${error && error.message}`;
    }
  };
  return [
    __realmGapWindow === __realmGapFrame.contentWindow,
    probe(() => typeof __realmGapWindow.postMessage),
    probe(() => {
      __realmGapWindow.postMessage({ type: "watchcat" }, "*");
      return "no-throw";
    }),
    probe(() => __realmGapWindow.document)
  ].join("|");
})()
"#,
        )
        .expect("cross-origin WindowProxy realm-gap probes should evaluate");

    assert_eq!(
        result,
        concat!(
            "true|function|no-throw|",
            "SecurityError:Blocked a frame with a different origin from accessing a cross-origin frame."
        ),
        "a live browsing context must retain only its safe cross-origin WindowProxy surface while its LocalWindow realm is between generations"
    );
    let requests = server.await.expect("realm-gap child server should finish");
    assert_eq!(requests.len(), 1);
}
