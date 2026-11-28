use super::*;

const RECEIVER_FIXTURE: &str =
    include_str!("../../../moli-renderer-v8/src/script_vm/tests/dom_xhr/receivers.js");

const CONVERSION_PROBE: &str = r#"
(() => {
  const assert = (value, message) => { if (!value) throw new Error(message); };
  const worker = typeof document === 'undefined';
  const descriptor = Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype, 'responseType');
  const xhr = new XMLHttpRequest();
  const invalidValues = [
    'JSON', 'arrayBuffer', 'nosuchtype', ' text ', 'text/html', 'json\0', '\ud800',
    'moz-blob', 'moz-chunked-text', 'moz-chunked-arraybuffer',
    undefined, null, false, 0, NaN, Infinity, 1n, {}, ['JSON']
  ];
  for (const type of ['', 'arraybuffer', 'blob', 'document', 'json', 'text']) {
    xhr.responseType = 'text';
    xhr.responseType = type;
    const expected = worker && type === 'document' ? 'text' : type;
    assert(xhr.responseType === expected, 'valid enum value: ' + type);
    for (const invalid of invalidValues) {
      xhr.responseType = invalid;
      assert(xhr.responseType === expected, 'invalid enum assignment preserves ' + expected);
    }
    assert(descriptor.set.call(xhr) === undefined, 'omitted setter value is ignored');
    assert(xhr.responseType === expected, 'omitted value preserves the response type');
  }
  let conversions = 0;
  xhr.responseType = {
    [Symbol.toPrimitive](hint) {
      assert(hint === 'string', 'enum conversion uses the string hint');
      ++conversions;
      return 'json';
    },
    toString() { throw new Error('unexpected second conversion'); }
  };
  assert(conversions === 1 && xhr.responseType === 'json', 'convert once');
  xhr.responseType = { toString() { xhr.responseType = 'blob'; return 'invalid'; } };
  assert(xhr.responseType === 'blob', 'ignored outer assignment preserves conversion side effects');
  const marker = {};
  let caught;
  try { xhr.responseType = { toString() { throw marker; } }; } catch (error) { caught = error; }
  assert(caught === marker && xhr.responseType === 'blob', 'preserve the original conversion exception');
  try { xhr.responseType = Symbol('type'); } catch (error) { caught = error; }
  assert(caught instanceof TypeError && xhr.responseType === 'blob', 'Symbols still throw');

  const sync = new XMLHttpRequest();
  sync.open('GET', 'http://example.test/response', false);
  for (const invalid of invalidValues) sync.responseType = invalid;
  assert(sync.responseType === '', 'invalid values bypass synchronous Window restrictions');
  caught = undefined;
  try { sync.responseType = 'json'; } catch (error) { caught = error; }
  if (worker) assert(!caught && sync.responseType === 'json', 'sync Worker accepts json');
  else assert(caught instanceof DOMException && caught.name === 'InvalidAccessError', 'sync Window rejects valid values');
  return 'ok';
})()
"#;

const BODY_CONVERSION_PROBE: &str =
    include_str!("../../../moli-renderer-v8/tests/fixtures/xhr-send-body-conversion.js");

fn assert_body_conversion_result(observed: &str, expected_checks: usize) {
    let result: serde_json::Value = serde_json::from_str(observed).expect("body conversion result");
    let checks = result["checks"].as_array().expect("body conversion checks");
    let failures: Vec<_> = checks
        .iter()
        .filter(|check| check["pass"] != true)
        .collect();
    assert!(
        failures.is_empty(),
        "body conversion failures: {failures:#?}"
    );
    assert_eq!(checks.len(), expected_checks);
    assert_eq!(result["state"], "pass");
}

#[test]
fn xml_http_request_send_callback_parses_webidl_body_argument() {
    let mut vm = new_storage_test_vm("https://xhr-send-callback-webidl.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const probe = callback => {
    try {
      const value = callback();
      return value === undefined ? 'undefined' : String(value);
    } catch (error) {
      return `throw:${error && error.name}`;
    }
  };
  const xhr = new XMLHttpRequest();
  xhr.open('POST', '/submit');
  const symbol = probe(() => xhr.send(Symbol('body')));
  const throwing = probe(() => xhr.send({ toString() { throw new RangeError('body'); } }));

  const get = new XMLHttpRequest();
  get.open('GET', '/ignored-body');
  const getSymbolBody = probe(() => get.send(Symbol('ignored')));

  const lowercaseGet = new XMLHttpRequest();
  lowercaseGet.open('get', '/ignored-lower-body');
  const lowercaseGetSymbolBody = probe(() => lowercaseGet.send(Symbol('ignored')));

  return [symbol, throwing, getSymbolBody, lowercaseGetSymbolBody].join('|');
})()
            "#,
        )
        .expect("xhr send callback WebIDL body probe should run");

    assert_eq!(
        result,
        "throw:TypeError|throw:RangeError|throw:TypeError|throw:TypeError"
    );
    vm.close().unwrap();
}

#[test]
fn xml_http_request_accessors_apply_webidl_conversion() {
    let mut vm = new_storage_test_vm("https://xhr-accessor-webidl.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const probe = callback => {
    try {
      const value = callback();
      return value === undefined ? 'undefined' : String(value);
    } catch (error) {
      return `throw:${error && error.name}`;
    }
  };
  const messageProbe = callback => {
    try {
      callback();
      return 'no-throw';
    } catch (error) {
      return String(error && error.message).includes('__lmXhrTimeout') ? 'leaked' : 'public';
    }
  };
  const xhr = new XMLHttpRequest();
  let responseTypeToStringCalls = 0;
  let withCredentialsValueOfCalls = 0;
  return [
    probe(() => { xhr.timeout = -1; return xhr.timeout; }),
    probe(() => { xhr.timeout = Symbol(); }),
    messageProbe(() => { xhr.timeout = Symbol(); }),
    probe(() => { xhr.timeout = { valueOf() { throw new RangeError('timeout'); } }; }),
    probe(() => {
      xhr.responseType = {
        toString() {
          responseTypeToStringCalls += 1;
          return 'json';
        }
      };
      return `${xhr.responseType}:${responseTypeToStringCalls}`;
    }),
    probe(() => { xhr.responseType = Symbol(); }),
    probe(() => { xhr.responseType = 'moz-blob'; return xhr.responseType; }),
    probe(() => {
      xhr.withCredentials = {
        valueOf() {
          withCredentialsValueOfCalls += 1;
          return false;
        }
      };
      return `${xhr.withCredentials}:${withCredentialsValueOfCalls}`;
    }),
    probe(() => { xhr.withCredentials = Symbol(); return xhr.withCredentials; })
  ].join('|');
})()
"#,
        )
        .expect("xhr accessor WebIDL conversion probe should run");

    assert_eq!(
        result,
        "4294967295|throw:TypeError|public|throw:RangeError|json:1|throw:TypeError|json|true:0|true"
    );
    vm.close().unwrap();
}

#[test]
fn progress_event_constructor_applies_webidl_init_conversion() {
    let mut vm = new_storage_test_vm("https://progress-event-webidl-args.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const probe = callback => {
    try {
      return String(callback());
    } catch (error) {
      return `throw:${error && error.name}`;
    }
  };
  const event = new ProgressEvent('progress', {
    bubbles: 1,
    cancelable: '',
    lengthComputable: 1,
    loaded: 1.9,
    total: NaN
  });
  const empty = new ProgressEvent('empty', null);
  const ownSlots = Object.getOwnPropertyNames(event)
    .filter(name => name.startsWith('__lmProgressEvent'))
    .sort()
    .join(',');
  const loadedGetter = Object.getOwnPropertyDescriptor(ProgressEvent.prototype, 'loaded').get;
  const fake = { __lmProgressEventLoaded: 99 };
  return [
    event.type,
    event.bubbles,
    event.cancelable,
    event.lengthComputable,
    event.loaded,
    event.total,
    empty.loaded,
    empty.total,
    probe(() => new ProgressEvent()),
    probe(() => new ProgressEvent('x', 1)),
    ownSlots,
    probe(() => loadedGetter.call(fake))
  ].join('|');
})()
"#,
        )
        .expect("ProgressEvent WebIDL argument conversion probe should run");

    assert_eq!(
        result,
        "progress|true|false|true|1.9|NaN|0|0|throw:TypeError|throw:TypeError||throw:TypeError"
    );
    vm.close().unwrap();
}

#[test]
fn progress_event_interface_matches_webidl_property_shape() {
    let mut vm = new_storage_test_vm("https://progress-event-interface-shape.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const protoDesc = Object.getOwnPropertyDescriptor(ProgressEvent, 'prototype');
  const attrs = ['lengthComputable', 'loaded', 'total'].map(name => {
    const desc = Object.getOwnPropertyDescriptor(ProgressEvent.prototype, name);
    let throws = false;
    try { ProgressEvent.prototype[name]; } catch (error) { throws = error.name === 'TypeError'; }
    return `${name}:${desc && desc.enumerable}:${desc && desc.configurable}:${throws}`;
  }).join(',');
  let enumerable = false;
  for (const key in window) {
    if (key === 'ProgressEvent') enumerable = true;
  }
  const beforeDelete = [
    typeof ProgressEvent,
    ProgressEvent.length,
    protoDesc && protoDesc.writable,
    protoDesc && protoDesc.enumerable,
    protoDesc && protoDesc.configurable,
    ProgressEvent.prototype.constructor === ProgressEvent,
    Object.getPrototypeOf(ProgressEvent.prototype) === Event.prototype,
    attrs,
    enumerable
  ];
  const deleteResult = delete window.ProgressEvent;
  return beforeDelete.concat([
    deleteResult,
    typeof window.ProgressEvent
  ]).join('|');
})()
"#,
        )
        .expect("ProgressEvent interface shape probe should run");

    assert_eq!(
        result,
        "function|1|false|false|false|true|true|lengthComputable:true:true:true,loaded:true:true:true,total:true:true:true|false|true|undefined"
    );
    vm.close().unwrap();
}

#[test]
fn xml_http_request_data_url_and_loadstart_state_transitions() {
    let mut vm = new_storage_test_vm("https://xhr-loadstart-data.test/");

    vm.eval_json(
        r#"
(() => {
  const first = new XMLHttpRequest();
  const events = globalThis.__xhrLoadstartEvents = [];
  const probe = callback => {
    try {
      callback();
      return 'ok';
    } catch (error) {
      return error && error.name;
    }
  };
  first.onloadstart = () => {
    events.push(`loadstart:${first.readyState}`);
    events.push(probe(() => first.setRequestHeader('General', 'Organa')));
    events.push(probe(() => { first.withCredentials = true; }));
    events.push(probe(() => first.send()));
    first.onloadstart = null;
    first.open('GET', 'data:,BB-8');
    first.send();
  };
  first.onload = () => events.push(`load:${first.responseText}`);
  first.open('GET', 'data:,R2-D2');
  first.send();

  const second = new XMLHttpRequest();
  second.onloadstart = () => {
    events.push(`abort-loadstart:${second.readyState}`);
    second.abort();
    events.push(`abort-after:${second.readyState}`);
  };
  second.onabort = () => events.push(`abort-event:${second.readyState}`);
  second.open('GET', 'data:,K-2SO');
  second.send();
})()
"#,
    )
    .expect("XHR data URL loadstart probe should run");
    vm.eval_json("0")
        .expect("follow-up checkpoint should drain queued XHR completion");
    let result = vm
        .eval_json("globalThis.__xhrLoadstartEvents.join('|')")
        .expect("XHR data URL loadstart events should be readable after microtasks");

    assert_eq!(
        result,
        "loadstart:1|InvalidStateError|InvalidStateError|InvalidStateError|abort-loadstart:1|abort-event:4|abort-after:0|load:BB-8"
    );
    vm.close().unwrap();
}

#[test]
fn xml_http_request_data_url_loads_materialized_body() {
    let mut vm = new_storage_test_vm("https://xhr-data-url.test/");

    vm.eval_json(
        r#"
(() => {
  globalThis.__xhrDataEvents = [];
  const xhr = new XMLHttpRequest();
  xhr.onload = () => __xhrDataEvents.push(`${xhr.status}:${xhr.responseText}:${xhr.responseURL}`);
  xhr.open('GET', 'data:text/plain;base64,QkItOA==');
  xhr.send();
})()
"#,
    )
    .expect("XHR data URL setup should run");
    vm.eval_json("0")
        .expect("follow-up checkpoint should drain queued data URL completion");
    let result = vm
        .eval_json("__xhrDataEvents.join('|')")
        .expect("XHR data URL event list should be readable");

    assert_eq!(result, "200:BB-8:data:text/plain;base64,QkItOA==");
    vm.close().unwrap();
}

#[test]
fn xml_http_request_queued_deliveries_keep_their_own_request_and_payload() {
    let mut vm = new_storage_test_vm("https://xhr-pending-owner.test/");
    vm.eval_json(
        r#"
(() => {
  const events = globalThis.__xhrPendingOwners = [];
  const cases = [
    ["text", "", "data:,old", "data:text/plain,new", xhr => xhr.responseText],
    ["binary", "arraybuffer", "data:,old", "data:application/octet-stream;base64,AP+A",
      xhr => Array.from(new Uint8Array(xhr.response))],
    ["json", "json", "data:,old", 'data:application/json,%7B%22new%22%3Atrue%7D',
      xhr => xhr.response],
    ["failure", "", "http://xhr-pending-owner.test:1/blocked", "data:text/plain,recovered",
      xhr => xhr.responseText]
  ];
  for (const [name, responseType, oldURL, newURL, read] of cases) {
    const xhr = new XMLHttpRequest();
    xhr.onload = () => events.push([name, "load", xhr.status, read(xhr)]);
    xhr.onerror = () => events.push([name, "error"]);
    xhr.open("GET", oldURL);
    xhr.responseType = responseType;
    xhr.send();
    queueMicrotask(() => events.push([name, "marker"]));
    xhr.open("GET", newURL);
    xhr.send();
  }
})()
"#,
    )
    .expect("XHR replacements should enqueue independent outcomes");
    vm.eval_json("0")
        .expect("queued XHR deliveries should reach their checkpoint");
    assert_eq!(
        vm.eval_json("JSON.stringify(__xhrPendingOwners)")
            .expect("XHR delivery order and response data"),
        r#"[["text","marker"],["text","load",200,"new"],["binary","marker"],["binary","load",200,[0,255,128]],["json","marker"],["json","load",200,{"new":true}],["failure","marker"],["failure","load",200,"recovered"]]"#
    );
    vm.close().unwrap();
}

#[test]
fn xml_http_request_queued_delivery_cannot_complete_an_aborted_or_reopened_request() {
    let mut vm = new_storage_test_vm("https://xhr-pending-retirement.test/");
    vm.eval_json(
        r#"
(() => {
  const events = globalThis.__xhrPendingRetirement = [];
  const aborted = globalThis.__xhrPendingAborted = new XMLHttpRequest();
  aborted.onload = () => events.push("unexpected aborted load");
  aborted.onabort = () => events.push(`abort:${aborted.readyState}`);
  aborted.onloadend = () => events.push(`loadend:${aborted.readyState}`);
  aborted.open("GET", "data:,aborted");
  aborted.send();
  aborted.abort();

  const reopened = globalThis.__xhrPendingReopened = new XMLHttpRequest();
  reopened.onload = () => events.push("unexpected reopened load");
  reopened.open("GET", "data:,obsolete");
  reopened.send();
  reopened.open("GET", "data:,not-sent");
  queueMicrotask(() => events.push("checkpoint"));
})()
"#,
    )
    .expect("pending XHRs should be cancellable or reusable before delivery");
    vm.eval_json("0")
        .expect("obsolete XHR deliveries should be discarded at the checkpoint");
    assert_eq!(
        vm.eval_json(
            "JSON.stringify([__xhrPendingRetirement, \
             [__xhrPendingAborted.readyState, __xhrPendingAborted.status, __xhrPendingAborted.responseText], \
             [__xhrPendingReopened.readyState, __xhrPendingReopened.status, __xhrPendingReopened.responseText]])"
        )
        .expect("retired XHR deliveries must not change current state"),
        r#"[["abort:4","loadend:4","checkpoint"],[0,0,""],[1,0,""]]"#
    );
    vm.close().unwrap();
}

#[test]
fn xml_http_request_dispatches_download_progress_before_done() {
    let mut vm = new_storage_test_vm("https://xhr-download-progress.test/");

    vm.eval_json(
        r#"
(() => {
  const xhr = new XMLHttpRequest();
  const events = globalThis.__xhrDownloadProgressEvents = [];
  xhr.addEventListener('readystatechange', () => events.push(`state:${xhr.readyState}`));
  for (const name of ['loadstart', 'progress', 'load', 'loadend']) {
    xhr.addEventListener(name, event => events.push(`${name}:${event.loaded}:${event.total}`));
  }
  xhr.open('GET', 'data:text/plain,progress');
  xhr.send();
})()
"#,
    )
    .expect("XHR download progress probe should run");
    vm.eval_json("0")
        .expect("follow-up checkpoint should drain queued XHR completion");

    assert_eq!(
        vm.eval_json("globalThis.__xhrDownloadProgressEvents.join('|')")
            .expect("XHR download progress events should be readable"),
        "state:1|loadstart:0:0|state:2|state:3|progress:8:8|state:4|load:8:8|loadend:8:8"
    );
    vm.close().unwrap();
}

#[test]
fn xml_http_request_sync_data_url_sets_response_url() {
    let mut vm = new_storage_test_vm("https://xhr-sync-data.test/page.html");

    let result = vm
        .eval_json(
            r#"
(() => {
  const xhr = new XMLHttpRequest();
  xhr.open('GET', 'data:,K-2SO', false);
  xhr.send();
  return [
    xhr.readyState,
    xhr.status,
    xhr.responseText,
    xhr.responseURL
  ].join('|');
})()
"#,
        )
        .expect("sync data URL XHR should complete synchronously");

    assert_eq!(result, "4|200|K-2SO|data:,K-2SO");
    vm.close().unwrap();
}

#[test]
fn xml_http_request_reopen_matches_sync_wpt_state_and_response_reset() {
    let mut vm = new_storage_test_vm("https://xhr-sync-reopen.test/page.html");

    let result = vm
        .eval_json(
            r#"
(() => {
  const replacedBeforeSend = new XMLHttpRequest();
  const replacedStates = [];
  replacedBeforeSend.onreadystatechange = () => replacedStates.push(replacedBeforeSend.readyState);
  replacedBeforeSend.open("GET", "data:,first");
  replacedBeforeSend.open("GET", "data:,second", false);
  replacedBeforeSend.send();

  const reopenedAfterSend = new XMLHttpRequest();
  const reopenedStates = [];
  reopenedAfterSend.onreadystatechange = () => reopenedStates.push(reopenedAfterSend.readyState);
  reopenedAfterSend.open("GET", "data:,complete", false);
  reopenedAfterSend.send();
  const completed = {
    readyState: reopenedAfterSend.readyState,
    status: reopenedAfterSend.status,
    statusText: reopenedAfterSend.statusText,
    responseText: reopenedAfterSend.responseText,
    responseURL: reopenedAfterSend.responseURL,
    hasHeaders: reopenedAfterSend.getAllResponseHeaders() !== ""
  };
  reopenedAfterSend.open("GET", "/replacement");
  const reset = {
    readyState: reopenedAfterSend.readyState,
    status: reopenedAfterSend.status,
    statusText: reopenedAfterSend.statusText,
    responseText: reopenedAfterSend.responseText,
    responseURL: reopenedAfterSend.responseURL,
    responseXML: reopenedAfterSend.responseXML,
    allHeaders: reopenedAfterSend.getAllResponseHeaders()
  };

  const pendingThenReopened = new XMLHttpRequest();
  const pendingThenReopenedStates = [];
  pendingThenReopened.onreadystatechange = () => {
    pendingThenReopenedStates.push(pendingThenReopened.readyState);
  };
  pendingThenReopened.open("GET", "data:,pending");
  pendingThenReopened.send();
  pendingThenReopened.open("GET", "data:,replacement", false);
  globalThis.__pendingThenReopened = pendingThenReopened;
  globalThis.__pendingThenReopenedStates = pendingThenReopenedStates;
  const pendingReset = {
    states: [...pendingThenReopenedStates],
    readyState: pendingThenReopened.readyState,
    status: pendingThenReopened.status,
    statusText: pendingThenReopened.statusText,
    responseText: pendingThenReopened.responseText,
    responseURL: pendingThenReopened.responseURL,
    responseXML: pendingThenReopened.responseXML,
    allHeaders: pendingThenReopened.getAllResponseHeaders()
  };
  return JSON.stringify({
    replacedStates,
    replacedResponse: replacedBeforeSend.responseText,
    reopenedStates,
    completed,
    reset,
    pendingReset
  });
})()
"#,
        )
        .expect("XHR sync reopen WPT probe should run");

    assert_eq!(
        result,
        r#"{"replacedStates":[1,4],"replacedResponse":"second","reopenedStates":[1,4,1],"completed":{"readyState":4,"status":200,"statusText":"OK","responseText":"complete","responseURL":"data:,complete","hasHeaders":true},"reset":{"readyState":1,"status":0,"statusText":"","responseText":"","responseURL":"","responseXML":null,"allHeaders":""},"pendingReset":{"states":[1],"readyState":1,"status":0,"statusText":"","responseText":"","responseURL":"","responseXML":null,"allHeaders":""}}"#
    );

    vm.eval_json("0")
        .expect("follow-up checkpoint should discard the canceled async XHR completion");
    let after_checkpoint = vm
        .eval_json(
            r#"JSON.stringify({
  states: __pendingThenReopenedStates,
  readyState: __pendingThenReopened.readyState,
  status: __pendingThenReopened.status,
  statusText: __pendingThenReopened.statusText,
  responseText: __pendingThenReopened.responseText,
  responseURL: __pendingThenReopened.responseURL,
  responseXML: __pendingThenReopened.responseXML,
  allHeaders: __pendingThenReopened.getAllResponseHeaders()
})"#,
        )
        .expect("canceled async XHR state should remain observable");
    assert_eq!(
        after_checkpoint,
        r#"{"states":[1],"readyState":1,"status":0,"statusText":"","responseText":"","responseURL":"","responseXML":null,"allHeaders":""}"#
    );
    vm.close().unwrap();
}

#[test]
fn xml_http_request_response_text_is_empty_before_loading_state() {
    let mut vm = new_storage_test_vm("https://xhr-response-text-state.test/");

    vm.eval_json(
        r#"
(() => {
  globalThis.__xhrResponseTextStates = [];
  const xhr = new XMLHttpRequest();
  __xhrResponseTextStates.push(`initial:${xhr.responseText}`);
  xhr.onreadystatechange = () => {
    __xhrResponseTextStates.push(`${xhr.readyState}:${xhr.responseText}`);
  };
  xhr.open('GET', 'data:,TEST');
  xhr.send();
})()
"#,
    )
    .expect("XHR responseText state setup should run");
    vm.eval_json("0")
        .expect("follow-up checkpoint should drain queued XHR completion");
    let result = vm
        .eval_json("__xhrResponseTextStates.join('|')")
        .expect("XHR responseText state log should be readable");

    assert_eq!(result, "initial:|1:|2:|3:TEST|4:TEST");
    vm.close().unwrap();
}

#[test]
fn legacy_event_initializers_apply_webidl_conversion() {
    let mut vm = new_storage_test_vm("https://legacy-event-webidl.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const probe = callback => {
    try {
      const value = callback();
      return value === undefined ? 'undefined' : String(value);
    } catch (error) {
      return `throw:${error && error.name}`;
    }
  };
  const base = new Event('before');
  base.initEvent(null, { valueOf() { throw new RangeError('bubbles'); } }, true);
  const created = document.createEvent({
    toString() {
      return 'UIEvents';
    }
  });
  const ui = new UIEvent('before');
  ui.initUIEvent({ toString() { return 'ui'; } }, 1, '', null, 5.9);
  const custom = new CustomEvent('before', { detail: 'old' });
  custom.initCustomEvent(undefined, 1, '', { toString() { return 'detail-object'; } });
  const text = document.createEvent('TextEvent');
  text.initTextEvent(null, true, 0, null, undefined);
  const composition = new CompositionEvent('before');
  composition.initCompositionEvent('compose', { valueOf() { throw new RangeError('bubbles'); } }, false, window, 'data');
  const keyboard = new KeyboardEvent('keydown', {
    ctrlKey: true,
    altKey: false,
    metaKey: false,
    shiftKey: true
  });
  return [
    `${base.type}:${base.bubbles}:${base.cancelable}`,
    `${created.constructor.name}:${created instanceof UIEvent}`,
    `${ui.type}:${ui.bubbles}:${ui.cancelable}:${ui.view === window}:${ui.detail}`,
    `${custom.type}:${custom.bubbles}:${custom.cancelable}:${custom.detail}`,
    `${text.type}:${text.bubbles}:${text.cancelable}:${text.view === window}:${text.data}`,
    `${composition.type}:${composition.bubbles}:${composition.cancelable}:${composition.view === window}:${composition.data}`,
    probe(() => document.createEvent()),
    probe(() => document.createEvent(Symbol())),
    probe(() => document.createEvent({ toString() { throw new RangeError('interface'); } })),
    probe(() => document.createEvent('MissingEvent')),
    probe(() => {
      const event = new Event('x');
      event.initEvent();
    }),
    probe(() => {
      const event = new Event('x');
      event.initEvent(Symbol());
    }),
    probe(() => {
      const event = new Event('x');
      event.initEvent({ toString() { throw new RangeError('type'); } });
    }),
    probe(() => {
      const event = new UIEvent('x');
      event.initUIEvent();
    }),
    probe(() => {
      const event = new UIEvent('x');
      event.initUIEvent(Symbol());
    }),
    probe(() => {
      const event = new UIEvent('x');
      event.initUIEvent('x', false, false, window, Symbol());
    }),
    probe(() => {
      const event = document.createEvent('TextEvent');
      event.initTextEvent('x', false, false, window, Symbol());
    }),
    probe(() => {
      const event = new CompositionEvent('x');
      event.initCompositionEvent({ toString() { throw new RangeError('type'); } });
    }),
    probe(() => keyboard.getModifierState('Control')),
    probe(() => keyboard.getModifierState(null)),
    probe(() => keyboard.getModifierState()),
    probe(() => keyboard.getModifierState(Symbol()))
  ].join('|');
})()
"#,
        )
        .expect("legacy event initializer WebIDL conversion probe should run");

    assert_eq!(
        result,
        "null:true:true|UIEvent:true|ui:true:false:true:5|undefined:true:false:detail-object|null:true:false:false:undefined|compose:true:false:true:data|throw:TypeError|throw:TypeError|throw:RangeError|throw:NotSupportedError|throw:TypeError|throw:TypeError|throw:RangeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:RangeError|true|false|throw:TypeError|throw:TypeError"
    );
    vm.close().unwrap();
}

#[test]
fn composition_event_legacy_initializer_requires_type_argument() {
    let mut vm = new_storage_test_vm("https://composition-event-legacy-init.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const event = new CompositionEvent('before', { data: 'before-data' });
  let missingArgumentError = null;
  try {
    event.initCompositionEvent();
  } catch (error) {
    missingArgumentError = error && error.name;
  }
  const afterFailure = [event.type, event.data];
  event.initCompositionEvent('after');
  return JSON.stringify({
    length: CompositionEvent.prototype.initCompositionEvent.length,
    missingArgumentError,
    afterFailure,
    initialized: [
      event.type,
      event.bubbles,
      event.cancelable,
      event.data
    ]
  });
})()
"#,
        )
        .expect("legacy CompositionEvent initializer probe should evaluate");

    assert_eq!(
        result,
        r#"{"length":1,"missingArgumentError":"TypeError","afterFailure":["before","before-data"],"initialized":["after",false,false,""]}"#,
    );
    vm.close().unwrap();
}

#[test]
fn xhr_generated_receivers_reject_invalid_objects_before_conversion_in_window() {
    let mut vm = new_storage_test_vm("https://xhr-receivers.test/");
    assert_eq!(
        vm.eval_json(&format!(
            "{RECEIVER_FIXTURE}\nxhrInvalidReceiverProbe(globalThis, globalThis)"
        ))
        .unwrap(),
        "ok"
    );
    vm.close().unwrap();
}

#[test]
fn xhr_generated_receivers_preserve_cross_realm_native_objects() {
    let mut vm = new_parsed_test_vm(
        "https://xhr-receivers.test/",
        "<!doctype html><body><iframe></iframe></body>",
    );
    vm.materialize_single_child_default_realm("XHR receiver realm")
        .unwrap();
    assert_eq!(
        vm.eval_json(&format!(
            r#"{RECEIVER_FIXTURE}
(() => {{
  const other = document.querySelector('iframe').contentWindow;
  for (const [callee, owner] of [[window, other], [other, window]]) {{
    xhrGenuineReceiverProbe(callee, owner);
    xhrInvalidReceiverProbe(callee, owner);
  }}
  return 'ok';
}})()"#
        ))
        .unwrap(),
        "ok"
    );
    vm.close().unwrap();
}

#[test]
fn window_xhr_response_type_ignores_invalid_enum_assignments() {
    let mut vm = new_storage_test_vm("https://xhr-response-type.test/");
    assert_eq!(vm.eval_json(CONVERSION_PROBE).unwrap(), "ok");
    vm.close().unwrap();
}

#[test]
fn xhr_response_type_accessors_validate_native_receivers_in_the_accessor_realm() {
    let mut vm = new_parsed_test_vm(
        "https://xhr-response-type-realms.test/",
        "<!doctype html><html><body></body></html>",
    );
    assert_eq!(vm.eval_json(r#"
(() => {
  const assert = (value, message) => { if (!value) throw new Error(message); };
  const frame = document.body.appendChild(document.createElement('iframe'));
  const owners = [window, frame.contentWindow];
  for (const owner of owners) {
    const {get, set} = Object.getOwnPropertyDescriptor(owner.XMLHttpRequest.prototype, 'responseType');
    for (const receiver of [null, undefined, {}, owner.XMLHttpRequest.prototype,
      Object.create(owner.XMLHttpRequest.prototype), Object.create(new owner.XMLHttpRequest()),
      new Proxy(new owner.XMLHttpRequest(), {}), {__lmXhrResponseType: 'text'}]) {
      let conversions = 0, caught;
      try { set.call(receiver, {toString() { ++conversions; return 'invalid'; }}); }
      catch (error) { caught = error; }
      assert(caught instanceof owner.TypeError && conversions === 0, 'validate receiver before conversion in setter realm');
      caught = undefined;
      try { get.call(receiver); } catch (error) { caught = error; }
      assert(caught instanceof owner.TypeError, 'getter rejects forged receivers in its realm');
    }
    for (const receiverOwner of owners) {
      const xhr = new receiverOwner.XMLHttpRequest();
      set.call(xhr, 'json');
      assert(get.call(xhr) === 'json', 'native receivers work across realms');
      let caught;
      try { set.call(xhr, Symbol()); } catch (error) { caught = error; }
      assert(caught instanceof owner.TypeError, 'conversion exception uses the setter realm');
    }
    class DerivedRequest extends owner.XMLHttpRequest {}
    const derived = new DerivedRequest();
    Object.setPrototypeOf(derived, null);
    set.call(derived, 'blob');
    assert(get.call(derived) === 'blob', 'native subclass identity survives prototype changes');
  }
  return 'ok';
})()
"#).unwrap(), "ok");
    vm.close().unwrap();
}

#[test]
fn window_xhr_send_body_converts_union_before_state_and_method() {
    let mut vm = new_storage_test_vm("https://xhr-body-conversion.test/");
    let observed = vm
        .eval_json(&format!(
            "{BODY_CONVERSION_PROBE}\nJSON.stringify(xhrSendBodyConversionProbe())"
        ))
        .expect("Window body conversion probe");
    assert_body_conversion_result(&observed, 1751);
    vm.close().unwrap();
}
