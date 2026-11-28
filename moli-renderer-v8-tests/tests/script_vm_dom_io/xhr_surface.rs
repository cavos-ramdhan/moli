use super::*;

#[test]
fn xml_http_request_surface_exposes_chromium_like_upload_and_accessor_shape() {
    let mut vm = new_storage_test_vm("https://xhr-surface-shape.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const xhr = new XMLHttpRequest();
  const xhrProto = XMLHttpRequest.prototype;
  const xhrEventTargetProto = XMLHttpRequestEventTarget.prototype;
  const uploadDesc = Object.getOwnPropertyDescriptor(xhrProto, 'upload');
  const responseURLDesc = Object.getOwnPropertyDescriptor(xhrProto, 'responseURL');
  const onloadDesc = Object.getOwnPropertyDescriptor(xhrEventTargetProto, 'onload');
  const protoKeys = Object.getOwnPropertyNames(xhrProto);
  return [
    typeof XMLHttpRequest,
    typeof XMLHttpRequestEventTarget,
    typeof XMLHttpRequestUpload,
    Object.getPrototypeOf(xhrProto) === xhrEventTargetProto,
    Object.getPrototypeOf(XMLHttpRequestUpload.prototype) === xhrEventTargetProto,
    Object.keys(xhr).length,
    Object.getOwnPropertyNames(xhr).length,
    protoKeys.includes('upload'),
    protoKeys.includes('responseURL'),
    protoKeys.includes('readyState'),
    !protoKeys.includes('onload'),
    xhr.responseURL === '',
    xhr.readyState === 0,
    xhr.status === 0,
    typeof xhr.upload,
    Object.prototype.toString.call(xhr.upload),
    xhr.upload.constructor.name,
    xhr.upload instanceof EventTarget,
    !!uploadDesc,
    uploadDesc.enumerable,
    uploadDesc.configurable,
    typeof uploadDesc.get,
    uploadDesc.set === undefined,
    !!responseURLDesc,
    responseURLDesc.enumerable,
    responseURLDesc.configurable,
    typeof responseURLDesc.get,
    responseURLDesc.set === undefined,
    !!onloadDesc,
    onloadDesc.enumerable,
    onloadDesc.configurable,
    typeof onloadDesc.get,
    typeof onloadDesc.set
  ].join('|');
})()
"#,
        )
        .expect("xhr surface probe should run");

    assert_eq!(
        result,
        "function|function|function|true|true|0|0|true|true|true|true|true|true|true|object|[object XMLHttpRequestUpload]|XMLHttpRequestUpload|true|true|true|true|function|true|true|true|true|function|true|true|true|true|function|function"
    );
    vm.close().unwrap();
}

#[test]
fn xml_http_request_constants_are_declared_on_constructor_and_prototype() {
    let mut vm = new_storage_test_vm("https://xhr-constants-declared.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const constants = [
    ["UNSENT", 0],
    ["OPENED", 1],
    ["HEADERS_RECEIVED", 2],
    ["LOADING", 3],
    ["DONE", 4]
  ];
  const descriptorShape = (owner, name, expected) => {
    const descriptor = Object.getOwnPropertyDescriptor(owner, name);
    return [
      name,
      descriptor && descriptor.value,
      descriptor && descriptor.value === expected,
      descriptor && descriptor.enumerable,
      descriptor && descriptor.writable,
      descriptor && descriptor.configurable
    ].join(":");
  };
  const xhr = new XMLHttpRequest();
  return JSON.stringify({
    constructor: constants.map(([name, value]) =>
      descriptorShape(XMLHttpRequest, name, value)
    ),
    prototype: constants.map(([name, value]) =>
      descriptorShape(XMLHttpRequest.prototype, name, value)
    ),
    instanceOwn: constants
      .map(([name]) => name)
      .filter(name => Object.prototype.hasOwnProperty.call(xhr, name)),
    keysContainConstants: Object.keys(XMLHttpRequest).some(name =>
      constants.some(([constant]) => constant === name)
    ) || Object.keys(XMLHttpRequest.prototype).some(name =>
      constants.some(([constant]) => constant === name)
    ),
    initialStateMatchesUnsent: xhr.readyState === XMLHttpRequest.UNSENT
  });
})()
"#,
        )
        .expect("XMLHttpRequest constants descriptor probe should evaluate");

    assert_eq!(
        result,
        r#"{"constructor":["UNSENT:0:true:true:false:false","OPENED:1:true:true:false:false","HEADERS_RECEIVED:2:true:true:false:false","LOADING:3:true:true:false:false","DONE:4:true:true:false:false"],"prototype":["UNSENT:0:true:true:false:false","OPENED:1:true:true:false:false","HEADERS_RECEIVED:2:true:true:false:false","LOADING:3:true:true:false:false","DONE:4:true:true:false:false"],"instanceOwn":[],"keysContainConstants":true,"initialStateMatchesUnsent":true}"#
    );
    vm.close().unwrap();
}

#[test]
fn xml_http_request_accessors_keep_instance_surface_clean() {
    let mut vm = new_storage_test_vm("https://xhr-accessor-state.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const xhr = new XMLHttpRequest();
  const firstUpload = xhr.upload;
  const secondUpload = xhr.upload;
  xhr.responseType = 'json';
  let invalid = 'missing';
  try {
    xhr.responseType = 'JSON';
    invalid = `ignored:${xhr.responseType}`;
  } catch (error) {
    invalid = `${error && error.name}:${xhr.responseType}`;
  }
  xhr.timeout = 250;
  xhr.withCredentials = true;
  xhr.onreadystatechange = () => 'ready';
  xhr.onload = () => 'load';
  return [
    firstUpload === secondUpload,
    xhr.responseType,
    invalid,
    xhr.timeout,
    xhr.withCredentials,
    typeof xhr.onreadystatechange,
    typeof xhr.onload,
    Object.keys(xhr).length,
    Object.getOwnPropertyNames(xhr).length,
    Object.getOwnPropertyNames(XMLHttpRequest.prototype).includes('responseType'),
    Object.getOwnPropertyNames(XMLHttpRequestEventTarget.prototype).includes('onload')
  ].join('|');
})()
"#,
        )
        .expect("xhr accessor state probe should run");

    assert_eq!(
        result,
        "true|json|ignored:json|250|true|function|function|0|0|true|true"
    );
    vm.close().unwrap();
}

#[test]
fn xml_http_request_rejects_timeouts_for_synchronous_document_requests() {
    let mut vm = new_storage_test_vm("https://xhr-sync-timeout.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const exceptionShape = callback => {
    try {
      callback();
      return "no-throw";
    } catch (error) {
      return {
        name: error.name,
        code: error.code,
        isDomException: error instanceof DOMException,
        message: error.message
      };
    }
  };

  let conversionCalls = 0;
  const afterOpen = new XMLHttpRequest();
  afterOpen.open("GET", "/after-open", false);
  const afterOpenError = exceptionShape(() => {
    afterOpen.timeout = {
      valueOf() {
        conversionCalls += 1;
        return 25;
      }
    };
  });
  const zeroError = exceptionShape(() => { afterOpen.timeout = 0; });

  const beforeOpen = new XMLHttpRequest();
  beforeOpen.timeout = 25;
  const beforeOpenError = exceptionShape(() => {
    beforeOpen.open("GET", "/before-open", false);
  });

  const asynchronous = new XMLHttpRequest();
  asynchronous.open("GET", "/async", true);
  asynchronous.timeout = 30;

  return JSON.stringify({
    afterOpenError,
    zeroError,
    conversionCalls,
    afterOpenTimeout: afterOpen.timeout,
    beforeOpenError,
    beforeOpenReadyState: beforeOpen.readyState,
    beforeOpenTimeout: beforeOpen.timeout,
    asynchronousTimeout: asynchronous.timeout
  });
})()
"#,
        )
        .expect("synchronous document XHR timeout probe should run");

    assert_eq!(
        result,
        r#"{"afterOpenError":{"name":"InvalidAccessError","code":15,"isDomException":true,"message":"Failed to set the 'timeout' property on 'XMLHttpRequest': Timeouts cannot be set for synchronous requests made from a document."},"zeroError":{"name":"InvalidAccessError","code":15,"isDomException":true,"message":"Failed to set the 'timeout' property on 'XMLHttpRequest': Timeouts cannot be set for synchronous requests made from a document."},"conversionCalls":1,"afterOpenTimeout":0,"beforeOpenError":{"name":"InvalidAccessError","code":15,"isDomException":true,"message":"Failed to execute 'open' on 'XMLHttpRequest': Synchronous requests must not set a timeout."},"beforeOpenReadyState":0,"beforeOpenTimeout":25,"asynchronousTimeout":30}"#
    );
    vm.close().unwrap();
}

#[test]
fn xml_http_request_rejects_response_types_for_synchronous_document_requests() {
    let mut vm = new_storage_test_vm("https://xhr-sync-response-type.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const shape = callback => {
    try {
      callback();
      return {name: "missing"};
    } catch (error) {
      return {
        name: error.name,
        code: error.code,
        isDomException: error instanceof DOMException,
        message: error.message
      };
    }
  };

  const beforeOpen = ["arraybuffer", "blob", "json", "text", "document"].map(type => {
    const xhr = new XMLHttpRequest();
    const events = [];
    xhr.onreadystatechange = () => events.push(xhr.readyState);
    xhr.responseType = type;
    const error = shape(() => xhr.open("GET", "/before-open", false));
    return {type, error, events, readyState: xhr.readyState, responseType: xhr.responseType};
  });

  const afterOpen = ["arraybuffer", "blob", "json", "text", "document"].map(type => {
    const xhr = new XMLHttpRequest();
    const events = [];
    xhr.onreadystatechange = () => events.push(xhr.readyState);
    xhr.open("GET", "/after-open", false);
    const error = shape(() => { xhr.responseType = type; });
    return {type, error, events, readyState: xhr.readyState, responseType: xhr.responseType};
  });

  const asynchronous = new XMLHttpRequest();
  asynchronous.open("GET", "/async", true);
  asynchronous.responseType = "json";

  return JSON.stringify({beforeOpen, afterOpen, asynchronous: asynchronous.responseType});
})()
"#,
        )
        .expect("synchronous document XHR responseType probe should run");

    let observed: serde_json::Value =
        serde_json::from_str(&result).expect("responseType probe should return JSON");
    let before = observed["beforeOpen"]
        .as_array()
        .expect("before-open matrix should be an array");
    let after = observed["afterOpen"]
        .as_array()
        .expect("after-open matrix should be an array");
    assert_eq!(before.len(), 5);
    assert_eq!(after.len(), 5);
    for entry in before {
        assert_eq!(entry["error"]["name"], "InvalidAccessError");
        assert_eq!(entry["error"]["code"], 15);
        assert_eq!(entry["error"]["isDomException"], true);
        assert_eq!(
            entry["error"]["message"],
            "Failed to execute 'open' on 'XMLHttpRequest': Synchronous requests from a document must not set a response type."
        );
        assert_eq!(entry["events"], serde_json::json!([]));
        assert_eq!(entry["readyState"], 0);
        assert_eq!(entry["responseType"], entry["type"]);
    }
    for entry in after {
        assert_eq!(entry["error"]["name"], "InvalidAccessError");
        assert_eq!(entry["error"]["code"], 15);
        assert_eq!(entry["error"]["isDomException"], true);
        assert_eq!(
            entry["error"]["message"],
            "Failed to set the 'responseType' property on 'XMLHttpRequest': The response type cannot be changed for synchronous requests made from a document."
        );
        assert_eq!(entry["events"], serde_json::json!([1]));
        assert_eq!(entry["readyState"], 1);
        assert_eq!(entry["responseType"], "");
    }
    assert_eq!(observed["asynchronous"], "json");
    vm.close().unwrap();
}

#[test]
fn xml_http_request_reopen_in_opened_state_does_not_repeat_readystatechange() {
    let mut vm = new_storage_test_vm("https://xhr-reopen.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const xhr = new XMLHttpRequest();
  const states = [];
  xhr.onreadystatechange = () => states.push(xhr.readyState);
  xhr.open("GET", "/first");
  xhr.open("GET", "/second", false);
  return JSON.stringify({states, readyState: xhr.readyState, status: xhr.status});
})()
"#,
        )
        .expect("XHR consecutive-open probe should run");

    assert_eq!(result, r#"{"states":[1],"readyState":1,"status":0}"#);
    vm.close().unwrap();
}

#[test]
fn xml_http_request_declared_state_slots_ignore_reflection_and_spoofing() {
    let mut vm = new_storage_test_vm("https://xhr-private-state.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const xhr = new XMLHttpRequest();
  const upload = xhr.upload;
  const internalNames = object => Object.getOwnPropertyNames(object)
    .filter(name =>
      name.startsWith('__lmXhr') ||
      name === '__lmMethod' ||
      name === '__lmUrl' ||
      name === '__lmResponseHeaders' ||
      name.startsWith('__moliXhr') ||
      name === '__moliChildBrowsingContextHandle')
    .sort();
  const ownNamesBefore = {
    xhr: internalNames(xhr),
    upload: internalNames(upload),
    xhrPrototype: internalNames(XMLHttpRequest.prototype),
    eventTargetPrototype: internalNames(XMLHttpRequestEventTarget.prototype)
  };

  XMLHttpRequest.prototype.__lmXhrReadyState = 99;
  XMLHttpRequest.prototype.__lmXhrStatus = 418;
  XMLHttpRequest.prototype.__lmXhrResponseType = 'arraybuffer';
  XMLHttpRequest.prototype.__lmXhrTimeout = 999;
  XMLHttpRequest.prototype.__lmXhrWithCredentials = false;
  XMLHttpRequestEventTarget.prototype.__moliXhrUsesSimpleEventTarget = false;

  xhr.__lmXhrReadyState = 99;
  xhr.__lmXhrStatus = 418;
  xhr.__lmXhrResponseType = 'arraybuffer';
  xhr.__lmXhrTimeout = 999;
  xhr.__lmXhrWithCredentials = false;
  xhr.__moliChildBrowsingContextHandle = 999999;
  upload.__lmXhrUpload = 'spoof';
  upload.__lmXhrUploadInProgress = true;

  xhr.responseType = 'json';
  xhr.timeout = 250;
  xhr.withCredentials = true;
  xhr.onload = () => 'load';
  upload.onload = () => 'upload-load';
  let listenerHits = 0;
  xhr.addEventListener('readystatechange', () => {
    listenerHits += xhr.readyState === 1 ? 1 : 10;
  });

  const fake = Object.create(XMLHttpRequest.prototype);
  fake.__lmXhrReadyState = 77;
  fake.__lmXhrStatus = 599;
  fake.__lmXhrResponseType = 'blob';
  fake.__lmXhrTimeout = 888;
  fake.__lmXhrWithCredentials = true;

  const fakeValues = [];
  for (const name of ['readyState', 'status', 'responseType', 'timeout', 'withCredentials', 'upload']) {
    try { fakeValues.push(String(fake[name])); }
    catch (error) {
      if (!(error instanceof TypeError)) throw error;
      fakeValues.push(error.name);
    }
  }

  xhr.open('GET', '/state');
  return JSON.stringify({
    ownNamesBefore,
    realValues: [
      xhr.readyState,
      xhr.status,
      xhr.responseType,
      xhr.timeout,
      xhr.withCredentials,
      typeof xhr.onload,
      typeof upload.onload,
      listenerHits
    ].join('|'),
    fakeValues: fakeValues.join('|')
  });
})()
"#,
        )
        .expect("XHR private state spoofing probe should run");

    assert_eq!(
        result,
        r#"{"ownNamesBefore":{"xhr":[],"upload":[],"xhrPrototype":[],"eventTargetPrototype":[]},"realValues":"1|0|json|250|true|function|function|1","fakeValues":"TypeError|TypeError|TypeError|TypeError|TypeError|TypeError"}"#
    );
    vm.close().unwrap();
}

#[test]
fn xml_http_request_send_flag_gates_with_credentials_and_resend() {
    let mut vm = new_storage_test_vm("https://xhr-send-flag-state.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  const names = [];
  const expectInvalidState = (callback) => {
    try {
      callback();
      names.push('missing');
    } catch (error) {
      names.push(`${error && error.name}:${error instanceof DOMException}`);
    }
  };

  const unopened = new XMLHttpRequest();
  expectInvalidState(() => unopened.send());

  const xhr = new XMLHttpRequest();
  xhr.withCredentials = true;
  xhr.open('GET', '/never-loaded');
  xhr.withCredentials = false;
  xhr.send();
  expectInvalidState(() => { xhr.withCredentials = true; });
  expectInvalidState(() => xhr.send());
  xhr.abort();
  xhr.withCredentials = true;
  names.push(String(xhr.withCredentials));
  return names.join('|');
})()
"#,
        )
        .expect("xhr send flag state probe should run");

    assert_eq!(
        result,
        "InvalidStateError:true|InvalidStateError:true|InvalidStateError:true|true"
    );
    vm.close().unwrap();
}
#[test]
fn xml_http_request_open_and_abort_keep_accessor_backed_state_without_own_props() {
    let mut vm = new_storage_test_vm("https://xhr-open-abort-surface.test/");

    let result = vm
        .eval_json(
            r#"
(() => {
  let aborted = false;
  let errored = false;
  let ended = false;
  let rsListener = false;
  let abortListener = false;
  let errorListener = false;
  let loadendListener = false;
  const xhr = new XMLHttpRequest();
  const progressShape = (event, type) =>
    event instanceof ProgressEvent &&
    event.type === type &&
    event.lengthComputable === false &&
    event.loaded === 0 &&
    event.total === 0 &&
    event.target === xhr &&
    event.currentTarget === xhr;
  xhr.onabort = event => { aborted = progressShape(event, 'abort'); };
  xhr.onerror = () => { errored = true; };
  xhr.onloadend = event => { ended = progressShape(event, 'loadend'); };
  xhr.addEventListener('readystatechange', () => { rsListener = xhr.readyState === 1; });
  xhr.addEventListener('abort', () => { abortListener = true; });
  xhr.addEventListener('error', () => { errorListener = true; });
  xhr.addEventListener('loadend', () => { loadendListener = true; });
  const invalidState = callback => {
    try {
      callback();
      return false;
    } catch (error) {
      return error && error.name === 'InvalidStateError' && error instanceof DOMException;
    }
  };
  xhr.responseType = 'json';
  xhr.timeout = 250;
  xhr.withCredentials = true;
  xhr.open('POST', '/submit');
  const afterOpen = [
    xhr.readyState === 1,
    xhr.status === 0,
    xhr.statusText === '',
    invalidState(() => xhr.responseText),
    xhr.responseURL === '',
    xhr.responseType === 'json',
    xhr.timeout === 250,
    xhr.withCredentials === true,
    Object.keys(xhr).length === 0,
    Object.getOwnPropertyNames(xhr).length === 0
  ];
  xhr.abort();
  return [
    ...afterOpen,
    xhr.readyState === 1,
    xhr.status === 0,
    xhr.statusText === '',
    xhr.responseURL === '',
    invalidState(() => xhr.responseXML),
    aborted,
    errored,
    ended,
    rsListener,
    abortListener,
    errorListener,
    loadendListener,
    Object.keys(xhr).length === 0,
    Object.getOwnPropertyNames(xhr).length === 0
  ].join('|');
})()
"#,
        )
        .expect("xhr open/abort surface probe should run");

    assert_eq!(
        result,
        "true|true|true|true|true|true|true|true|true|true|true|true|true|true|true|false|false|false|true|false|false|false|true|true"
    );
    vm.close().unwrap();
}

#[test]
fn xml_http_request_abort_uses_internal_state_and_resets_completed_response() {
    let mut vm = new_storage_test_vm("https://xhr-abort-internal-state.test/");
    let result = vm
        .eval_json(
            r#"
(() => {
  const xhr = new XMLHttpRequest();
  const state = Object.getOwnPropertyDescriptor(XMLHttpRequest.prototype, "readyState").get;
  const states = [];
  let aborts = 0;
  xhr.onreadystatechange = () => states.push(state.call(xhr));
  xhr.onabort = () => ++aborts;
  Object.defineProperty(xhr, "readyState", { get() { throw new Error("public readyState read"); } });
  xhr.abort();
  const unsent = state.call(xhr);
  xhr.open("POST", "data:text/plain,complete", false);
  xhr.abort();
  const opened = state.call(xhr);
  xhr.send({ toString() { xhr.abort(); return "payload"; } });
  const completed = [state.call(xhr), xhr.status, xhr.responseText];
  xhr.abort();
  return JSON.stringify({ unsent, opened, completed,
    reset: [state.call(xhr), xhr.status, xhr.statusText, xhr.responseText,
      xhr.responseURL, xhr.getAllResponseHeaders()], states, aborts });
})()
"#,
        )
        .expect("abort should use private state and clear a completed response without events");
    assert_eq!(
        result,
        r#"{"unsent":0,"opened":1,"completed":[4,200,"complete"],"reset":[0,0,"","","",""],"states":[1,4],"aborts":0}"#
    );
    vm.close().unwrap();
}

#[test]
fn xml_http_request_abort_preserves_request_started_by_readystatechange() {
    let mut vm = new_storage_test_vm("https://xhr-abort-reopen.test/");
    vm.eval_json(
        r#"
(() => {
  const xhr = new XMLHttpRequest();
  const events = globalThis.__xhrAbortReopenEvents = [];
  let restarted = false;
  xhr.onreadystatechange = () => {
    if (xhr.readyState === 4 && !restarted) {
      restarted = true;
      events.push(`abort-ready:${xhr.readyState}:${xhr.status}`);
      xhr.open("GET", "data:text/plain,second");
      xhr.send();
      events.push(`reopened:${xhr.readyState}`);
    }
  };
  xhr.onloadstart = () => {
    if (!restarted) {
      xhr.abort();
      events.push(`after-abort:${xhr.readyState}`);
    }
  };
  xhr.onabort = () => events.push(`abort:${xhr.readyState}`);
  xhr.onload = () => events.push(`load:${xhr.responseText}`);
  xhr.onloadend = () => events.push(`loadend:${xhr.readyState}`);
  xhr.open("GET", "data:text/plain,first");
  xhr.send();
})()
"#,
    )
    .expect("abort readystatechange should be able to reopen and send another request");
    vm.eval_json("0")
        .expect("follow-up checkpoint should deliver the replacement request");
    assert_eq!(
        vm.eval_json("__xhrAbortReopenEvents.join('|')")
            .expect("replacement request events"),
        "abort-ready:4:0|reopened:1|abort:1|loadend:1|after-abort:1|load:second|loadend:4"
    );
    vm.close().unwrap();
}

#[test]
fn xml_http_request_methods_apply_webidl_argument_conversion() {
    let mut vm = new_storage_test_vm("https://xhr-webidl-args.test/");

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
  xhr.open('GET', '/headers');
  const mimeXhr = new XMLHttpRequest();
  return [
    probe(() => (new XMLHttpRequest()).open('GET', '/sync', false)),
    probe(() => (new XMLHttpRequest()).open('GET')),
    probe(() => (new XMLHttpRequest()).open('G\u0100T', '/')),
    probe(() => (new XMLHttpRequest()).open('GET', '/', true, Symbol())),
    probe(() => xhr.setRequestHeader('X-Test', 'one')),
    probe(() => xhr.setRequestHeader('X-\u0100', 'value')),
    probe(() => xhr.setRequestHeader('X-Test', Symbol())),
    probe(() => xhr.getResponseHeader(Symbol())),
    probe(() => mimeXhr.overrideMimeType()),
    probe(() => mimeXhr.overrideMimeType(Symbol())),
    probe(() => mimeXhr.overrideMimeType({
      toString() {
        throw new RangeError('mime');
      }
    })),
    probe(() => mimeXhr.overrideMimeType(undefined))
  ].join('|');
})()
"#,
        )
        .expect("xhr WebIDL argument conversion probe should run");

    assert_eq!(
        result,
        "undefined|throw:TypeError|throw:TypeError|throw:TypeError|undefined|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError|throw:RangeError|undefined"
    );
    vm.close().unwrap();
}
#[test]
fn xml_http_request_set_request_header_preserves_validation_order() {
    let mut vm = new_storage_test_vm("https://xhr-header-validation.test/");
    let result = vm
        .eval_json(
            r#"
(() => {
  const probe = callback => {
    try {
      return callback() === undefined ? "undefined" : "unexpected return value";
    } catch (error) {
      return error instanceof DOMException
        ? "DOM:" + error.name + ":" + error.code : error.name;
    }
  };
  const unopened = new XMLHttpRequest();
  const xhr = new XMLHttpRequest();
  xhr.open("GET", "/headers");
  const conversions = [];
  const entered = new XMLHttpRequest();
  return JSON.stringify({
    unopenedBadSyntax: probe(() => unopened.setRequestHeader("bad:name", "bad\nvalue")),
    unopenedNonByteString: probe(() => unopened.setRequestHeader("X-Test", "\u0100")),
    forbiddenUnopened: probe(() => unopened.setRequestHeader("Host", "example.test")),
    invalidNames: ["", "x y", "x:y", "\u00ff", "\u007f"].map(
      name => probe(() => xhr.setRequestHeader(name, "ok"))),
    invalidValues: ["x\0x", "x\rx", "x\nx"].map(
      value => probe(() => xhr.setRequestHeader("X-Test", value))),
    forbiddenBadValue: probe(() => xhr.setRequestHeader("Host", "x\nx")),
    forbiddenValidValue: probe(() => xhr.setRequestHeader("Host", "example.test")),
    emptyValue: probe(() => xhr.setRequestHeader("X-Test", "")),
    normalizedLineEnds: probe(() => xhr.setRequestHeader("X-Test", "\r\n \tvalue\r\n ")),
    otherBytes: probe(() => xhr.setRequestHeader("X-Test", "\u000b\u000c\u0085\u00a0")),
    reentrantConversion: probe(() => entered.setRequestHeader({
      toString() { conversions.push("name"); return "X-Test"; }
    }, {
      toString() {
        conversions.push("value");
        entered.open("GET", "/headers");
        return " value ";
      }
    })),
    conversions
  });
})()
"#,
        )
        .expect("XHR request header validation probe should run");
    let observed: serde_json::Value =
        serde_json::from_str(&result).expect("parse XHR header validation result");
    assert_eq!(
        observed,
        serde_json::json!({
            "unopenedBadSyntax": "DOM:InvalidStateError:11",
            "unopenedNonByteString": "TypeError",
            "forbiddenUnopened": "DOM:InvalidStateError:11",
            "invalidNames": vec!["DOM:SyntaxError:12"; 5],
            "invalidValues": vec!["DOM:SyntaxError:12"; 3],
            "forbiddenBadValue": "DOM:SyntaxError:12",
            "forbiddenValidValue": "undefined",
            "emptyValue": "undefined",
            "normalizedLineEnds": "undefined",
            "otherBytes": "undefined",
            "reentrantConversion": "undefined",
            "conversions": ["name", "value"],
        })
    );
    vm.close().unwrap();
}
