use super::*;

#[tokio::test(flavor = "current_thread")]
async fn headers_for_each_visits_live_entries_in_window_and_worker() {
    let fixture = include_str!("../../../../tests/fixtures/headers-foreach.js");
    for worker in [false, true] {
        let loader = static_http_loader([]);
        let mut vm =
            new_page_task_executor_test_vm_with_loader("https://headers-foreach.test/", &loader);
        vm.eval("globalThis.headersForEachResult = null;").unwrap();
        let script = if worker {
            let source = format!(
                "{fixture}\nheadersForEachProbe().then(postMessage, error => postMessage({{error: String(error.stack || error)}}));"
            );
            format!(
                r#"
                const workerUrl = URL.createObjectURL(new Blob([{}], {{type: 'text/javascript'}}));
                const worker = new Worker(workerUrl);
                const finish = value => {{
                    headersForEachResult = value;
                    worker.terminate();
                    URL.revokeObjectURL(workerUrl);
                }};
                worker.onmessage = event => finish(event.data);
                worker.onerror = event => {{ finish({{error: event.message}}); event.preventDefault(); }};
                "#,
                serde_json::to_string(&source).unwrap()
            )
        } else {
            format!(
                "{fixture}\nheadersForEachProbe().then(value => {{ headersForEachResult = value; }}, error => {{ headersForEachResult = {{error: String(error.stack || error)}}; }});"
            )
        };
        vm.eval(&script).unwrap();
        advance_page_task_executor_until_eval_equals(
            &mut vm,
            &loader,
            "String(headersForEachResult !== null)",
            "true",
            "Headers.forEach checks should finish",
        )
        .await;
        let result: serde_json::Value =
            serde_json::from_str(&vm.eval("JSON.stringify(headersForEachResult)").unwrap())
                .unwrap();
        let checks = result["checks"]
            .as_array()
            .unwrap_or_else(|| panic!("worker={worker}: {result}"));
        let failures: Vec<_> = checks
            .iter()
            .filter(|check| check["pass"] != true)
            .collect();
        assert_eq!(result["state"], "pass", "worker={worker}: {failures:?}");
        assert_eq!(checks.len(), 36, "worker={worker}");
    }
}

#[tokio::test]
async fn headers_for_each_uses_callback_relevant_realm() {
    let mut vm = new_storage_test_vm("https://headers-callback-realm.test/");

    vm.eval(
        r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement("html"));
  const body = document.body || root.appendChild(document.createElement("body"));
  const frame = document.createElement("iframe");
  body.appendChild(frame);
  globalThis.__headersCallbackFrame = frame;
})()
"#,
    )
    .expect("Headers.forEach callback realm setup should evaluate");
    assert_initial_about_blank_child_completed_synchronously_for_test(
        &mut vm,
        "Headers.forEach callback realm setup",
    )
    .await;
    let _ = materialize_single_child_default_realm_for_test(
        &mut vm,
        "Headers.forEach callback realm setup",
    );

    let result = vm
        .eval(
            r#"
(() => {
  const child = __headersCallbackFrame.contentWindow;
  const headers = new Headers([['X-Realm', 'ok']]);
  child.__headersOwner = headers;
  child.__headersSeen = [];
  child.__headersRealmMarker = 'child';
  const callback = child.Function(
    'value',
    'name',
    'owner',
    `globalThis.__headersSeen.push([
      globalThis.__headersRealmMarker,
      this.receiverMarker,
      name,
      value,
      owner === globalThis.__headersOwner
    ].join(':'));
    if (name === 'x-realm') owner.append('x-tail', 'tail');`
  );
  headers.forEach(callback, { receiverMarker: 'parent-this' });
  return JSON.stringify({
    callbackRealm: Object.getPrototypeOf(callback) === child.Function.prototype,
    seen: child.__headersSeen,
  });
})()
"#,
        )
        .expect("cross-Realm Headers.forEach callback should evaluate");

    assert_eq!(
        result,
        r#"{"callbackRealm":true,"seen":["child:parent-this:x-realm:ok:true","child:parent-this:x-tail:tail:true"]}"#
    );
}

#[tokio::test]
async fn form_data_and_url_search_params_for_each_use_callback_relevant_realm() {
    let mut vm = new_storage_test_vm("https://pair-iterable-callback-realm.test/");

    vm.eval(
        r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement("html"));
  const body = document.body || root.appendChild(document.createElement("body"));
  const frame = document.createElement("iframe");
  body.appendChild(frame);
  globalThis.__pairIterableCallbackFrame = frame;
})()
"#,
    )
    .expect("pair-iterable callback realm setup should evaluate");
    assert_initial_about_blank_child_completed_synchronously_for_test(
        &mut vm,
        "pair-iterable callback realm setup",
    )
    .await;
    let _ = materialize_single_child_default_realm_for_test(
        &mut vm,
        "pair-iterable callback realm setup",
    );

    let result = vm
        .eval(
            r#"
(() => {
  const child = __pairIterableCallbackFrame.contentWindow;
  const formData = new FormData();
  formData.append('form', 'value');
  const searchParams = new URLSearchParams('search=value');
  child.__pairIterableOwners = { formData, searchParams };
  child.__pairIterableSeen = [];
  child.__pairIterableRealmMarker = 'child';

  const makeCallback = child.Function(
    'kind',
    `return function(value, key, owner) {
      globalThis.__pairIterableSeen.push([
        globalThis.__pairIterableRealmMarker,
        this.receiverMarker,
        kind,
        key,
        value,
        owner === globalThis.__pairIterableOwners[kind]
      ].join(':'));
    }`
  );
  const formCallback = makeCallback('formData');
  const searchCallback = makeCallback('searchParams');
  formData.forEach(formCallback, { receiverMarker: 'parent-this' });
  searchParams.forEach(searchCallback, { receiverMarker: 'parent-this' });

  return JSON.stringify({
    formCallbackRealm:
      Object.getPrototypeOf(formCallback) === child.Function.prototype,
    searchCallbackRealm:
      Object.getPrototypeOf(searchCallback) === child.Function.prototype,
    seen: child.__pairIterableSeen
  });
})()
"#,
        )
        .expect("cross-Realm pair-iterable callbacks should evaluate");

    assert_eq!(
        result,
        r#"{"formCallbackRealm":true,"searchCallbackRealm":true,"seen":["child:parent-this:formData:form:value:true","child:parent-this:searchParams:search:value:true"]}"#
    );
}

#[tokio::test]
async fn response_headers_keep_receiver_realm_across_borrowed_getters_and_clones() {
    let mut vm = new_storage_test_vm("https://headers-owner-realm.test/");
    vm.eval(
        r#"
const root = document.documentElement || document.appendChild(document.createElement('html'));
const body = document.body || root.appendChild(document.createElement('body'));
globalThis.headersFrame = document.createElement('iframe');
body.appendChild(headersFrame);
"#,
    )
    .unwrap();
    assert_initial_about_blank_child_completed_synchronously_for_test(&mut vm, "Headers realm")
        .await;
    let _ = materialize_single_child_default_realm_for_test(&mut vm, "Headers realm");
    let result = vm.eval(r#"
(() => {
  const check = (value, label) => { if (!value) throw new Error(label); };
  const child = headersFrame.contentWindow;
  const parentHeaders = Headers;
  const childHeaders = child.Headers;
  const parentResponse = new Response('parent', {headers: {'x-realm': 'parent'}});
  const childResponse = new child.Response('child', {headers: {'x-realm': 'child'}});
  const parentGetter = Object.getOwnPropertyDescriptor(Response.prototype, 'headers').get;
  const childGetter = Object.getOwnPropertyDescriptor(child.Response.prototype, 'headers').get;
  const descriptors = [globalThis, child].map(realm => Object.getOwnPropertyDescriptor(realm, 'Headers'));
  for (const realm of [globalThis, child]) Object.defineProperty(realm, 'Headers', {
    configurable: true, get() { throw new Error('public Headers lookup'); }
  });
  try {
    for (const [response, clone, ctor, getter, value] of [
      [parentResponse, child.Response.prototype.clone.call(parentResponse), parentHeaders, childGetter, 'parent'],
      [childResponse, Response.prototype.clone.call(childResponse), childHeaders, parentGetter, 'child']
    ]) {
      check(getter.call(response) === response.headers, 'borrowed getter returns associated Headers');
      for (const entry of [response, clone]) {
        const headers = entry.headers;
        check(Object.getPrototypeOf(headers) === ctor.prototype && headers instanceof ctor,
          'Headers must use the response realm');
        check(headers.get === ctor.prototype.get && Reflect.ownKeys(headers).length === 0,
          'Headers must share realm prototype methods');
        check(headers.get('x-realm') === value, 'cross-realm entries');
        check(ctor.prototype.get.call(headers, 'x-realm') === value, 'branded receiver');
      }
    }
    return 'ok';
  } finally {
    [globalThis, child].forEach((realm, index) => Object.defineProperty(realm, 'Headers', descriptors[index]));
  }
})()
"#).unwrap();
    assert_eq!(result, "ok");
}

#[tokio::test(flavor = "current_thread")]
async fn response_backing_slots_ignore_reflection_and_spoofing() {
    let loader = static_http_loader(std::iter::empty::<String>());
    let mut vm =
        new_storage_page_task_executor_test_vm_with_loader("https://response-slots.test/", &loader);

    vm.eval(
        r#"
(() => {
  const probe = (callback) => {
    try {
      return String(callback());
    } catch (error) {
      return `throw:${error && error.name}`;
    }
  };
  const internalNames = (object) => Object.getOwnPropertyNames(object)
    .filter((name) => name.startsWith('__lmResponse'))
    .sort()
    .join(',');
  const nullable = (value) => value === null ? 'null' : String(value);

  const response = new Response('payload', {
    status: 201,
    statusText: 'Created',
    headers: [['Content-Type', 'text/plain'], ['X-Original', '1']],
  });
  const initial = [
    internalNames(Response.prototype),
    internalNames(response),
    response.status,
    response.statusText,
    response.ok,
    response.type,
    response.url,
    response.redirected,
    response.headers.get('X-Original'),
    response.bodyUsed,
  ].join('|');

  const spoofEntries = {
    __lmResponseStatus: 599,
    __lmResponseStatusText: 'Spoofed',
    __lmResponseOk: false,
    __lmResponseUrl: 'https://spoofed.invalid/',
    __lmResponseRedirected: true,
    __lmResponseType: 'opaque',
    __lmResponseHeadersObject: new Headers([['X-Spoof', 'bad']]),
    __lmResponseBody: null,
    __lmResponseBodyUsed: true,
  };
  for (const [name, value] of Object.entries(spoofEntries)) {
    Object.defineProperty(Response.prototype, name, {
      value,
      configurable: true,
    });
    Object.defineProperty(response, name, {
      value,
      configurable: true,
    });
  }

  const clone = response.clone();
  const cloneInitial = [
    clone.status,
    clone.statusText,
    clone.ok,
    clone.type,
    clone.url,
    clone.redirected,
    clone.headers.get('X-Original'),
    nullable(clone.headers.get('X-Spoof')),
    clone.bodyUsed,
  ].join('|');

  const errorResponse = Response.error();
  errorResponse.__lmResponseStatus = 200;
  errorResponse.__lmResponseType = 'basic';
  errorResponse.__lmResponseBodyUsed = true;
  errorResponse.__lmResponseHeadersObject = new Headers([['X-Error-Spoof', 'bad']]);
  const errorClone = errorResponse.clone();
  const errorSurface = [
    errorResponse.status,
    errorResponse.ok,
    errorResponse.type,
    errorResponse.url,
    errorResponse.redirected,
    errorResponse.body === null,
    errorResponse.bodyUsed,
    nullable(errorResponse.headers.get('X-Error-Spoof')),
    errorClone.status,
    errorClone.type,
    errorClone.body === null,
    errorClone.bodyUsed,
  ].join('|');

  const fake = Object.create(Response.prototype);
  const bodyOutcome = async (prototype, method, receiver) => {
    let value;
    try {
      value = prototype[method].call(receiver);
    } catch (error) {
      return `throw:${error && error.name}`;
    }
    const isPromise = value instanceof Promise;
    try {
      await value;
      return `resolved:${isPromise}`;
    } catch (error) {
      return `rejected:${isPromise}:${error && error.name}`;
    }
  };
  const fakeSurface = [
    probe(() => fake.status),
    probe(() => fake.headers),
    probe(() => fake.bodyUsed),
    probe(() => Response.prototype.clone.call(fake)),
  ].join('|');

  globalThis.__responseSlotProbe = {
    initial,
    cloneInitial,
    errorSurface,
    fakeSurface,
    consumed: null,
    fakeBodyMethods: null,
  };
  Promise.all([response.text(), clone.text()]).then(
    ([text, cloneText]) => {
      globalThis.__responseSlotProbe.consumed = [
        text,
        cloneText,
        response.bodyUsed,
        clone.bodyUsed,
        probe(() => response.clone()),
      ].join('|');
    },
    (error) => {
      globalThis.__responseSlotProbe.consumed = `reject:${error && error.name}`;
    }
  );
  Promise.all(["arrayBuffer", "blob", "bytes", "formData", "json", "text"]
    .map((method) => bodyOutcome(Response.prototype, method, fake))).then((outcomes) => {
      globalThis.__responseSlotProbe.fakeBodyMethods = outcomes.join("|");
    });
})()
"#,
    )
    .expect("Response private slot spoofing setup should evaluate");

    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(__responseSlotProbe.consumed !== null && __responseSlotProbe.fakeBodyMethods !== null)",
        "true",
        "response_backing_slots_ignore_reflection_and_spoofing",
    )
    .await;
    let result = vm
        .eval("JSON.stringify(globalThis.__responseSlotProbe)")
        .expect("Response private slot spoofing probe result should evaluate");

    assert_eq!(
        result,
        r#"{"initial":"||201|Created|true|default||false|1|false","cloneInitial":"201|Created|true|default||false|1|null|false","errorSurface":"0|false|error||false|true|false|null|0|error|true|false","fakeSurface":"throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError","consumed":"payload|payload|true|true|throw:TypeError","fakeBodyMethods":"rejected:true:TypeError|rejected:true:TypeError|rejected:true:TypeError|rejected:true:TypeError|rejected:true:TypeError|rejected:true:TypeError"}"#
    );
}

#[tokio::test(flavor = "current_thread")]
async fn request_backing_slots_ignore_reflection_and_spoofing() {
    let loader = static_http_loader(std::iter::empty::<String>());
    let mut vm =
        new_storage_page_task_executor_test_vm_with_loader("https://request-slots.test/", &loader);

    vm.eval(
        r#"
(() => {
  const probe = (callback) => {
    try {
      return String(callback());
    } catch (error) {
      return `throw:${error && error.name}`;
    }
  };
  const internalNames = (object) => Object.getOwnPropertyNames(object)
    .filter((name) => name.startsWith('__lmRequest') || name.startsWith('__lmNetworkBodySource'))
    .sort()
    .join(',');
  const nullable = (value) => value === null ? 'null' : String(value);

  const request = new Request('/source', {
    method: 'POST',
    body: 'payload',
    headers: [['X-Original', '1']],
    cache: 'reload',
    credentials: 'include',
    redirect: 'manual',
    duplex: 'half'
  });
  const initial = [
    internalNames(Request.prototype),
    internalNames(request),
    request.method,
    request.url,
    request.headers.get('X-Original'),
    request.cache,
    request.credentials,
    request.redirect,
    request.bodyUsed
  ].join('|');

  const spoofSource = {
    __lmNetworkBodySourceKind: 'bytes',
    __lmBody: 'spoof-body'
  };
  const spoofEntries = {
    __lmRequestMethod: 'GET',
    __lmRequestUrl: 'data:text/plain,spoof-url',
    __lmRequestHeaders: new Headers([['X-Spoof', 'bad']]),
    __lmRequestCache: 'only-if-cached',
    __lmRequestCredentials: 'omit',
    __lmRequestRedirect: 'error',
    __lmRequestBody: null,
    __lmRequestBodyUsed: true,
    __lmNetworkBodySource: spoofSource
  };
  for (const [name, value] of Object.entries(spoofEntries)) {
    Object.defineProperty(Request.prototype, name, {
      value,
      configurable: true
    });
    Object.defineProperty(request, name, {
      value,
      configurable: true
    });
  }

  const clone = request.clone();
  const inherited = new Request(request);
  const inheritedSurface = [
    inherited.method,
    inherited.url,
    inherited.headers.get('X-Original'),
    nullable(inherited.headers.get('X-Spoof')),
    inherited.cache,
    inherited.credentials,
    inherited.redirect,
    inherited.bodyUsed
  ].join('|');
  const cloneSurface = [
    clone.method,
    clone.url,
    clone.headers.get('X-Original'),
    nullable(clone.headers.get('X-Spoof')),
    clone.cache,
    clone.credentials,
    clone.redirect,
    clone.bodyUsed
  ].join('|');

  const fetchRequest = new Request('data:text/plain,fetch-ok');
  fetchRequest.__lmRequestUrl = 'data:text/plain,fetch-bad';
  fetchRequest.__lmNetworkBodySource = spoofSource;

  const fake = Object.create(Request.prototype);
  const bodyOutcome = async (prototype, method, receiver) => {
    let value;
    try {
      value = prototype[method].call(receiver);
    } catch (error) {
      return `throw:${error && error.name}`;
    }
    const isPromise = value instanceof Promise;
    try {
      await value;
      return `resolved:${isPromise}`;
    } catch (error) {
      return `rejected:${isPromise}:${error && error.name}`;
    }
  };
  const fakeSurface = [
    probe(() => fake.method),
    probe(() => fake.headers),
    probe(() => fake.bodyUsed),
    probe(() => Request.prototype.clone.call(fake)),
  ].join('|');

  globalThis.__requestSlotProbe = {
    initial,
    inheritedSurface,
    cloneSurface,
    fakeSurface,
    consumed: null,
    fakeBodyMethods: null
  };
  Promise.all([
    request.text().then(value => `resolve:${value}`, error => `reject:${error && error.name}`),
    clone.text(),
    inherited.text(),
    fetch(fetchRequest).then((response) => response.text())
  ]).then(
    ([text, cloneText, inheritedText, fetchText]) => {
      globalThis.__requestSlotProbe.consumed = [
        text,
        cloneText,
        inheritedText,
        fetchText,
        request.bodyUsed,
        clone.bodyUsed,
        inherited.bodyUsed,
        probe(() => request.clone())
      ].join('|');
    },
    (error) => {
      globalThis.__requestSlotProbe.consumed = `reject:${error && error.name}`;
    }
  );
  Promise.all(["arrayBuffer", "blob", "bytes", "formData", "json", "text"]
    .map((method) => bodyOutcome(Request.prototype, method, fake))).then((outcomes) => {
      globalThis.__requestSlotProbe.fakeBodyMethods = outcomes.join("|");
    });
})()
"#,
    )
    .expect("Request private slot spoofing setup should evaluate");

    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(__requestSlotProbe.consumed !== null && __requestSlotProbe.fakeBodyMethods !== null)",
        "true",
        "request_backing_slots_ignore_reflection_and_spoofing",
    )
    .await;
    let result = vm
        .eval("JSON.stringify(globalThis.__requestSlotProbe)")
        .expect("Request private slot spoofing probe result should evaluate");

    assert_eq!(
        result,
        r#"{"initial":"||POST|https://request-slots.test/source|1|reload|include|manual|false","inheritedSurface":"POST|https://request-slots.test/source|1|null|reload|include|manual|false","cloneSurface":"POST|https://request-slots.test/source|1|null|reload|include|manual|false","fakeSurface":"throw:TypeError|throw:TypeError|throw:TypeError|throw:TypeError","consumed":"reject:TypeError|payload|payload|fetch-ok|true|true|true|throw:TypeError","fakeBodyMethods":"rejected:true:TypeError|rejected:true:TypeError|rejected:true:TypeError|rejected:true:TypeError|rejected:true:TypeError|rejected:true:TypeError"}"#
    );
}

#[tokio::test(flavor = "current_thread")]
async fn request_constructor_rejects_used_or_locked_inherited_body() {
    let loader = static_http_loader(std::iter::empty::<String>());
    let mut vm =
        new_storage_page_task_executor_test_vm_with_loader("https://request-body.test/", &loader);

    vm.eval(
        r#"
(() => {
  const probe = callback => {
    try {
      return String(callback());
    } catch (error) {
      return `throw:${error && error.name}`;
    }
  };
  const request = new Request("/used", {
    method: "POST",
    body: "payload",
    duplex: "half"
  });
  const cloneBefore = request.clone();
  const locked = request.clone();
  locked.body.getReader();
  const inheritedBefore = new Request(request);

  globalThis.__requestBodyUsedProbe = {
    bodyIsStream: request.body instanceof ReadableStream,
    bodyUsedBefore: request.bodyUsed,
    lockedNew: probe(() => new Request(locked)),
    lockedClone: probe(() => locked.clone()),
    done: null
  };

  Promise.all([
    request.text().then(value => `resolve:${value}`, error => `reject:${error && error.name}`),
    cloneBefore.text(),
    inheritedBefore.text(),
    request.text().then(
      value => `resolve:${value}`,
      error => `reject:${error && error.name}`
    )
  ]).then(
    ([requestText, cloneText, inheritedText, secondRead]) => {
      Object.assign(globalThis.__requestBodyUsedProbe, {
        requestText,
        cloneText,
        inheritedText,
        secondRead,
        bodyUsedAfter: request.bodyUsed,
        afterReplacement: probe(() => new Request(request, {
          body: "replacement",
          duplex: "half"
        }).bodyUsed),
        afterNew: probe(() => new Request(request)),
        afterClone: probe(() => request.clone()),
        done: "ok"
      });
    },
    error => {
      globalThis.__requestBodyUsedProbe.done = `reject:${error && error.name}`;
    }
  );
})()
"#,
    )
    .expect("Request bodyUsed probe setup should evaluate");

    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(__requestBodyUsedProbe.done !== null)",
        "true",
        "request_constructor_rejects_used_or_locked_inherited_body",
    )
    .await;
    let result = vm
        .eval("JSON.stringify(globalThis.__requestBodyUsedProbe)")
        .expect("Request bodyUsed probe result should evaluate");

    assert_eq!(
        result,
        r#"{"bodyIsStream":true,"bodyUsedBefore":true,"lockedNew":"throw:TypeError","lockedClone":"throw:TypeError","done":"ok","requestText":"reject:TypeError","cloneText":"payload","inheritedText":"payload","secondRead":"reject:TypeError","bodyUsedAfter":true,"afterReplacement":"false","afterNew":"throw:TypeError","afterClone":"throw:TypeError"}"#
    );
}

#[tokio::test(flavor = "current_thread")]
async fn fetch_disturbs_the_input_request_body_before_network_completion() {
    let loader = static_http_loader(std::iter::empty::<String>());
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://request-fetch-body-used.test/",
        &loader,
    );

    vm.eval(
        r#"
(() => {
  const request = new Request("data:text/plain,done", {
    method: "POST",
    body: "payload"
  });
  const outcome = globalThis.__fetchRequestBodyUsed = {
    before: request.bodyUsed,
    immediate: null,
    clone: null,
    text: null
  };
  const promise = fetch(request);
  outcome.immediate = request.bodyUsed;
  try {
    request.clone();
    outcome.clone = "resolved";
  } catch (error) {
    outcome.clone = error && error.name;
  }
  promise.then(response => response.text()).then(text => {
    outcome.text = text;
  });
})()
"#,
    )
    .expect("fetch Request body disturbance probe should run");
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(__fetchRequestBodyUsed.text !== null)",
        "true",
        "fetch_disturbs_the_input_request_body_before_network_completion",
    )
    .await;

    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__fetchRequestBodyUsed)")
            .expect("fetch Request body disturbance result should evaluate"),
        r#"{"before":false,"immediate":true,"clone":"TypeError","text":"done"}"#
    );
}

#[test]
fn window_fetch_document_csp_blocks_connect_src_and_dispatches_event() {
    let mut vm = new_storage_test_vm("https://fetch-connect-csp.test/");
    vm.set_response_content_security_policies(&[String::from("connect-src 'none'")]);

    vm.eval(
        r#"
(() => {
  globalThis.__fetchCspEvents = [];
  globalThis.__fetchCspResult = "pending";
  self.addEventListener("securitypolicyviolation", event => {
    __fetchCspEvents.push({
      blockedURI: event.blockedURI,
      effectiveDirective: event.effectiveDirective,
      disposition: event.disposition,
      instance: event instanceof SecurityPolicyViolationEvent
    });
  });
  fetch("data:text/plain,ok").then(
    () => { __fetchCspResult = "resolved"; },
    (error) => {
      __fetchCspResult = {
        name: error && error.name,
        csp: String(error && error.message).includes("Content Security Policy")
      };
    }
  );
  return "scheduled";
})()
"#,
    )
    .expect("fetch CSP block setup should evaluate");

    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        1
    );

    let result = vm
        .eval(
            "JSON.stringify({ ...globalThis.__fetchCspResult, events: globalThis.__fetchCspEvents })",
        )
        .expect("fetch CSP rejection should settle");

    assert_eq!(
        result,
        r#"{"name":"TypeError","csp":true,"events":[{"blockedURI":"data","effectiveDirective":"connect-src","disposition":"enforce","instance":true}]}"#
    );
}

#[test]
fn window_fetch_document_csp_report_only_dispatches_without_blocking() {
    let mut vm = new_storage_test_vm("https://fetch-connect-report-only.test/");
    vm.set_response_content_security_report_only_policies(&[String::from("connect-src 'none'")]);

    vm.eval(
        r#"
(() => {
  globalThis.__fetchReportOnlyEvents = [];
  globalThis.__fetchReportOnlyResult = "pending";
  self.addEventListener("securitypolicyviolation", event => {
    __fetchReportOnlyEvents.push({
      blockedURI: event.blockedURI,
      effectiveDirective: event.effectiveDirective,
      disposition: event.disposition,
      instance: event instanceof SecurityPolicyViolationEvent
    });
  });
  fetch("data:text/plain,ok").then(
    (response) => {
      __fetchReportOnlyResult = { status: response.status };
    },
    (error) => { __fetchReportOnlyResult = "rejected:" + (error && error.name); }
  );
  return "scheduled";
})()
"#,
    )
    .expect("fetch CSP report-only setup should evaluate");

    assert_eq!(
        drain_pre_domcontentloaded_non_script_page_tasks_for_test(&mut vm),
        1
    );

    let result = vm
        .eval(
            "JSON.stringify({ ...globalThis.__fetchReportOnlyResult, events: globalThis.__fetchReportOnlyEvents })",
        )
        .expect("fetch CSP report-only request should settle");

    assert_eq!(
        result,
        r#"{"status":200,"events":[{"blockedURI":"data","effectiveDirective":"connect-src","disposition":"report","instance":true}]}"#
    );
}
