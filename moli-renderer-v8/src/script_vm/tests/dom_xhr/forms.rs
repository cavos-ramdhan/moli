use super::*;

mod blob_download;
mod dialog;
mod event_activation;
mod named_lookup;
mod select_state_styles;
mod wrappers;

#[test]
fn labels_follow_connected_controls_owner_document_across_child_frames() {
    for depth in [1, 2] {
        let mut vm = new_parsed_test_vm(
            "https://child-labels.test/",
            "<!doctype html><label for=note>Parent</label><input id=note>",
        );
        let result = vm.eval(&format!(r#"
(() => {{
  const assert = (condition, message) => {{ if (!condition) throw new Error(message); }};
  let child = document;
  for (let i = 0; i < {depth}; ++i) {{
    const frame = child.createElement('iframe');
    frame.srcdoc = '<!doctype html><body></body>';
    child.body.appendChild(frame);
    child = frame.contentDocument;
  }}
  child.body.innerHTML = '<label id=explicit for=note>Note</label><label id=implicit>Implicit<input id=note></label>';
  const input = child.getElementById('note');
  const labels = input.labels;
  assert(Array.from(labels, label => label.id).join(',') === 'explicit,implicit', 'child labels in tree order');
  assert(child.getElementById('explicit').control === input, 'reverse association');
  assert(document.getElementById('note').labels[0].textContent === 'Parent', 'parent association stays separate');
  child.getElementById('explicit').htmlFor = 'other';
  assert(labels.length === 1 && labels[0].id === 'implicit', 'existing NodeList updates after htmlFor mutation');
  input.type = 'hidden';
  assert(input.labels === null && labels.length === 0, 'non-labelable input');
  input.type = 'text';
  assert(labels.length === 1, 'restored labelability');
  const host = child.createElement('div');
  child.body.appendChild(host);
  const shadow = host.attachShadow({{mode:'open'}});
  shadow.innerHTML = '<label for=note>Shadow</label><input id=note>';
  const shadowInput = shadow.querySelector('input');
  assert(shadowInput.labels.length === 1 && shadowInput.labels[0].textContent === 'Shadow', 'shadow tree association');
  assert(input.labels.length === 1, 'shadow labels do not cross tree scopes');
  child.body.appendChild(input);
  assert(labels.length === 0, 'moving out of the implicit label updates the existing NodeList');
  child.getElementById('explicit').htmlFor = 'note';
  assert(labels.length === 1 && labels[0].id === 'explicit', 'association stays in the child Document after moving');
  return 'ok';
}})()
"#)).expect("child frame label lists must use the control's current Document");
        assert_eq!(result, "ok");
    }
}

#[test]
fn html_form_indexed_properties_shadow_prototype_and_reject_delete() {
    let mut vm = new_parsed_test_vm(
        "https://form-indexed-properties.test/",
        r#"
<!doctype html>
<form id="form">
  <input type="radio" name="radio1" id="r1" value="1">
  <input type="radio" name="radio2" id="r2" value="2">
</form>
"#,
    );

    vm.exec(
        r#"
(() => {
  const form = document.getElementById("form");
  const oldItem = form[0];
  const oldDesc = Object.getOwnPropertyDescriptor(form, 0);
  Object.prototype[0] = 5;
  try {
    const deleteResult = delete form[0];
    let strictDelete = "missing";
    try {
      (function () {
        "use strict";
        delete form[0];
      })();
      strictDelete = "no-throw";
    } catch (error) {
      strictDelete = error.name;
    }
    globalThis.__moliFormIndexedDeleteProbe = JSON.stringify({
      initial: oldItem && oldItem.id,
      descriptorValue: oldDesc && oldDesc.value && oldDesc.value.id,
      enumerable: oldDesc && oldDesc.enumerable,
      configurable: oldDesc && oldDesc.configurable,
      writable: oldDesc && oldDesc.writable,
      afterProto: form[0] === oldItem,
      deleteResult,
      afterDelete: form[0] === oldItem,
      strictDelete,
      afterStrictDelete: form[0] === oldItem
    });
  } finally {
    delete Object.prototype[0];
  }
})()
"#,
        None,
    )
    .expect("HTMLFormElement indexed property deletion probe should execute");

    let result = vm
        .eval("globalThis.__moliFormIndexedDeleteProbe")
        .expect("HTMLFormElement indexed property deletion probe result should evaluate");

    assert_eq!(
        result,
        r#"{"initial":"r1","descriptorValue":"r1","enumerable":true,"configurable":true,"writable":false,"afterProto":true,"deleteResult":false,"afterDelete":true,"strictDelete":"TypeError","afterStrictDelete":true}"#
    );
}

#[test]
fn html_form_indexed_properties_match_wpt_sequence() {
    let mut vm = new_parsed_test_vm(
        "https://form-indexed-properties-wpt-sequence.test/",
        r#"
<!doctype html>
<div id="test">
<form id=form>
<input type="radio" name="radio1" id="r1" value=1>
<input type="radio" name="radio2" id="r2" value=2>
</form>
</div>
"#,
    );

    vm.exec(
        r#"
(() => {
  const out = [];
  function check(condition, label) {
    out.push(condition ? label + ":ok" : label + ":fail");
  }
  var form = document.getElementById("form");
  check(form[0] === document.getElementById("r1"), "first-index-0");
  check(form[1] === document.getElementById("r2"), "first-index-1");
  check(form[2] === undefined, "first-index-2");
  check(form[-1] === undefined, "first-index-negative");

  form = document.getElementById("form");
  var old_item = form[0];
  var old_desc = Object.getOwnPropertyDescriptor(form, 0);
  check(old_desc.value === old_item, "desc-value");
  check(old_desc.enumerable, "desc-enumerable");
  check(old_desc.configurable, "desc-configurable");
  check(!old_desc.writable, "desc-writable");

  Object.prototype[0] = 5;
  const harnessLikeThis = {
    cleanup_callbacks: [],
    _user_defined_cleanup_count: 0,
    _add_cleanup(callback) {
      this.cleanup_callbacks.push(callback);
    },
    add_cleanup(callback) {
      this._user_defined_cleanup_count += 1;
      this._add_cleanup(callback);
    }
  };
  try {
    harnessLikeThis.add_cleanup(function () { delete Object.prototype[0]; });
    check(form[0] === old_item, "after-prototype");
    delete form[0];
    check(form[0] === old_item, "after-delete");
    let strictDelete = "no-throw";
    try {
      (function() { "use strict"; delete form[0]; })();
    } catch (error) {
      strictDelete = error.name;
    }
    check(strictDelete === "TypeError", "strict-delete");
    check(form[0] === old_item, "after-strict-delete");
  } finally {
    delete Object.prototype[0];
  }
  globalThis.__moliFormIndexedWptSequence = out.join("|");
})()
"#,
        None,
    )
    .expect("HTMLFormElement WPT indexed sequence should execute");

    let result = vm
        .eval("globalThis.__moliFormIndexedWptSequence")
        .expect("HTMLFormElement WPT indexed sequence result should evaluate");

    assert_eq!(
        result,
        "first-index-0:ok|first-index-1:ok|first-index-2:ok|first-index-negative:ok|desc-value:ok|desc-enumerable:ok|desc-configurable:ok|desc-writable:ok|after-prototype:ok|after-delete:ok|strict-delete:ok|after-strict-delete:ok"
    );
}

#[test]
fn abort_signal_listener_uses_callback_relevant_realm_and_exact_window_lifetime() {
    let mut vm = new_parsed_test_vm(
        "https://abort-signal-callback-realm.test/",
        "<!doctype html><html><body></body></html>",
    );

    vm.eval(
        r#"
(() => {
  const iframe = document.createElement("iframe");
  iframe.srcdoc = "<!doctype html><html><body></body></html>";
  document.body.appendChild(iframe);
  globalThis.__abortListenerRealmFrame = iframe;
  return "ready";
})()
"#,
    )
    .expect("cross-Realm AbortSignal listener setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();

    let result = vm
        .eval(
            r#"
(() => {
  const iframe = globalThis.__abortListenerRealmFrame;
  const other = iframe.contentWindow;
  const controller = new AbortController();
  const signal = controller.signal;

  globalThis.__abortListenerCallFacts = [];
  const crossRealmCallable = other.Function(
    "event",
    `"use strict";
     parent.__abortListenerCallFacts = [
       this === parent.__abortListenerSignal,
       globalThis === parent.__abortListenerExpectedRealm,
       window.event === event,
       event.currentTarget === parent.__abortListenerSignal
     ];`
  );
  globalThis.__abortListenerSignal = signal;
  globalThis.__abortListenerExpectedRealm = other;
  signal.addEventListener("cross-realm", crossRealmCallable);
  signal.dispatchEvent(new Event("cross-realm"));

  let reported = null;
  const missingOperation = new other.Object();
  const onError = event => {
    reported = {
      relevantTypeError:
        event.error instanceof other.TypeError &&
        !(event.error instanceof TypeError),
      targetIsCallbackWindow: event.currentTarget === other
    };
    event.preventDefault();
  };
  other.addEventListener("error", onError);
  signal.addEventListener("missing", missingOperation);
  const missingResult = signal.dispatchEvent(new Event("missing"));
  other.removeEventListener("error", onError);

  globalThis.__retiredAbortListenerCalls = 0;
  const retiredCallback = other.Function(
    "parent.__retiredAbortListenerCalls++;"
  );
  signal.addEventListener("retired", retiredCallback);
  iframe.remove();
  const retiredResult = signal.dispatchEvent(new Event("retired"));

  return JSON.stringify({
    callFacts: globalThis.__abortListenerCallFacts,
    missingResult,
    reported,
    childDetached: iframe.contentWindow === null,
    retiredResult,
    retiredCalls: globalThis.__retiredAbortListenerCalls
  });
})()
"#,
        )
        .expect("cross-Realm AbortSignal listener invocation should evaluate");

    assert_eq!(
        result,
        r#"{"callFacts":[true,true,true,true],"missingResult":true,"reported":{"relevantTypeError":true,"targetIsCallbackWindow":true},"childDetached":true,"retiredResult":true,"retiredCalls":0}"#
    );
}

#[test]
fn detached_form_post_submission_uses_request_body_not_query() {
    let mut vm = new_parsed_test_vm(
        "https://detached-form-post.test/page.html",
        r#"<iframe id="frame"></iframe>"#,
    );

    vm.eval(
        r#"
(() => {
  const frame = document.getElementById('frame');
  frame.srcdoc = '<body></body>';
  const doc = frame.contentDocument;
  const form = doc.createElement('form');
  form.setAttribute('method', 'post');
  form.setAttribute('action', 'https://detached-form-post.test/submit?existing=1');
  const input = doc.createElement('input');
  input.name = 'a b';
  input.value = 'c+d';
  form.appendChild(input);
  doc.body.appendChild(form);
  form.submit();
})()
"#,
    )
    .expect("detached POST form submit should evaluate");

    let handle = vm
        ._context_host
        .borrow()
        .child_browsing_context_handle_by_index(0)
        .expect("test iframe should have a child browsing context");
    let pending = vm
        ._context_host
        .borrow()
        .child_browsing_context_pending_live_navigation_for_test(handle)
        .expect("POST form submit should queue a pending child navigation");
    let crate::native_bridge::ChildBrowsingContextBootstrap::Request(request) = pending else {
        panic!("POST form submit should use request navigation, got {pending:?}");
    };

    assert_eq!(
        request.url.as_str(),
        "https://detached-form-post.test/submit?existing=1"
    );
    assert_eq!(request.method, "POST");
    assert_eq!(request.body.as_deref(), Some(&b"a+b=c%2Bd"[..]));
    assert_eq!(
        request.request_headers,
        vec![(
            "Content-Type".to_owned(),
            "application/x-www-form-urlencoded".to_owned()
        )]
    );
}

#[test]
fn top_level_form_post_submission_queues_navigation_request() {
    let mut vm = new_storage_test_vm("https://top-level-form-post.test/page.html");

    vm.eval(
        r#"
(() => {
  const form = document.createElement('form');
  form.method = 'post';
  form.action = '/submit?existing=1';
  const input = document.createElement('input');
  input.name = 'a b';
  input.value = 'c+d';
  form.appendChild(input);
  (document.body || document.documentElement || document).appendChild(form);
  form.submit();
})()
"#,
    )
    .expect("top-level POST form submit should evaluate");

    let pending = vm
        .take_pending_location_navigation_with_seed()
        .expect("top-level POST form submit should queue a pending navigation request");
    assert_eq!(
        pending.url.as_str(),
        "https://top-level-form-post.test/submit?existing=1"
    );
    assert_eq!(pending.request_method, "POST");
    assert_eq!(pending.request_body.as_deref(), Some(&b"a+b=c%2Bd"[..]));
    assert_eq!(
        pending.request_headers,
        vec![(
            "Content-Type".to_owned(),
            "application/x-www-form-urlencoded".to_owned()
        )]
    );
}

#[test]
fn prevented_top_level_form_post_does_not_queue_navigation_request() {
    let mut vm = new_storage_test_vm("https://prevented-form-post.test/page.html");

    let result = vm
        .eval(
            r#"
(() => {
  const form = document.createElement('form');
  form.method = 'post';
  form.action = '/submit';
  const input = document.createElement('input');
  input.name = 'token';
  input.value = 'secret';
  form.appendChild(input);
  (document.body || document.documentElement || document).appendChild(form);
  navigation.onnavigate = event => {
    event.preventDefault();
  };
  form.submit();
  return 'prevented';
})()
"#,
        )
        .expect("prevented top-level POST form submit should evaluate");

    assert_eq!(result, "prevented");
    assert!(
        vm.take_pending_location_navigation_with_seed().is_none(),
        "a canceled navigate event must not leak the POST body into a pending navigation"
    );
}

#[test]
fn detached_form_submission_uses_document_encoding_for_urlencoded_body() {
    let mut vm = new_parsed_test_vm(
        "https://detached-form-gbk-post.test/page.html",
        r#"<iframe id="frame"></iframe>"#,
    );
    vm.document_runtime.set_document_character_set("GBK");

    vm.eval(
        r#"
(() => {
  const frame = document.getElementById('frame');
  frame.srcdoc = '<body></body>';
  const doc = frame.contentDocument;
  const form = doc.createElement('form');
  form.setAttribute('method', 'post');
  form.setAttribute('action', 'https://detached-form-gbk-post.test/submit');

  const charset = doc.createElement('input');
  charset.name = '_charset_';
  form.appendChild(charset);

  const upperCharset = doc.createElement('input');
  upperCharset.name = '_CHARSET_';
  upperCharset.value = 'literal';
  form.appendChild(upperCharset);

  const input = doc.createElement('input');
  input.name = 'q';
  input.value = '家居';
  form.appendChild(input);

  doc.body.appendChild(form);
  form.submit();
})()
"#,
    )
    .expect("detached GBK POST form submit should evaluate");

    let handle = vm
        ._context_host
        .borrow()
        .child_browsing_context_handle_by_index(0)
        .expect("test iframe should have a child browsing context");
    let pending = vm
        ._context_host
        .borrow()
        .child_browsing_context_pending_live_navigation_for_test(handle)
        .expect("POST form submit should queue a pending child navigation");
    let crate::native_bridge::ChildBrowsingContextBootstrap::Request(request) = pending else {
        panic!("POST form submit should use request navigation, got {pending:?}");
    };

    assert_eq!(
        request.body.as_deref(),
        Some(&b"_charset_=GBK&_CHARSET_=GBK&q=%BC%D2%BE%D3"[..])
    );
}
#[test]
fn form_submission_rewrites_charset_control_from_accept_charset() {
    let mut vm = new_storage_test_vm("https://form-charset-submit.test/page.html");

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const host = document.body;
  const frame = document.createElement('iframe');
  frame.name = 'target';
  host.appendChild(frame);

  const form = document.createElement('form');
  form.action = '/common/blank.html';
  form.target = 'target';
  form.setAttribute('accept-charset', 'iso-8859-1');

  const input = document.createElement('input');
  input.type = 'hidden';
  input.name = '_charset_';
  form.appendChild(input);

  const upperInput = document.createElement('input');
  upperInput.type = 'hidden';
  upperInput.name = '_CHARSET_';
  upperInput.value = 'literal';
  form.appendChild(upperInput);

  host.appendChild(form);
  form.submit();
})()
"#,
    )
    .expect("charset form submission should evaluate");

    let handle = vm
        ._context_host
        .borrow()
        .child_browsing_context_handle_by_index(0)
        .expect("test iframe should have a child browsing context");
    let pending = vm
        ._context_host
        .borrow()
        .child_browsing_context_pending_live_navigation_for_test(handle)
        .expect("form submit should queue a pending child navigation");
    let crate::native_bridge::ChildBrowsingContextBootstrap::Url(url) = pending else {
        panic!("GET form submit should use URL navigation, got {pending:?}");
    };

    assert_eq!(
        url.as_str(),
        "https://form-charset-submit.test/common/blank.html?_charset_=windows-1252&_CHARSET_=windows-1252"
    );

    let form_data_value = vm
        .eval(
            r#"
(() => {
  const form = document.querySelector('form');
  return new FormData(form).get('_charset_');
})()
"#,
        )
        .expect("FormData charset value should evaluate");
    assert_eq!(form_data_value, "UTF-8");

    let upper_form_data_value = vm
        .eval(
            r#"
(() => {
  const form = document.querySelector('form');
  return new FormData(form).get('_CHARSET_');
})()
"#,
        )
        .expect("FormData uppercase charset value should evaluate");
    assert_eq!(upper_form_data_value, "UTF-8");
}
#[test]
fn form_get_submission_uses_document_encoding_for_query() {
    let mut vm = new_storage_test_vm("https://form-gbk-submit.test/page.html");
    vm.document_runtime.set_document_character_set("GBK");

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const frame = document.createElement('iframe');
  frame.name = 'target';
  document.body.appendChild(frame);

  const form = document.createElement('form');
  form.action = '/search';
  form.target = 'target';

  const charset = document.createElement('input');
  charset.type = 'hidden';
  charset.name = '_charset_';
  form.appendChild(charset);

  const input = document.createElement('input');
  input.name = 'q';
  input.value = '家居';
  form.appendChild(input);

  document.body.appendChild(form);
  form.submit();
})()
"#,
    )
    .expect("GBK GET form submission should evaluate");

    let handle = vm
        ._context_host
        .borrow()
        .child_browsing_context_handle_by_index(0)
        .expect("test iframe should have a child browsing context");
    let pending = vm
        ._context_host
        .borrow()
        .child_browsing_context_pending_live_navigation_for_test(handle)
        .expect("GET form submit should queue a pending child navigation");
    let crate::native_bridge::ChildBrowsingContextBootstrap::Url(url) = pending else {
        panic!("GET form submit should use URL navigation, got {pending:?}");
    };

    assert_eq!(
        url.as_str(),
        "https://form-gbk-submit.test/search?_charset_=GBK&q=%BC%D2%BE%D3"
    );
}
#[test]
fn form_post_submission_uses_document_encoding_for_urlencoded_body() {
    let mut vm = new_storage_test_vm("https://form-gbk-post.test/page.html");
    vm.document_runtime.set_document_character_set("GBK");

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const frame = document.createElement('iframe');
  frame.name = 'target';
  document.body.appendChild(frame);

  const form = document.createElement('form');
  form.method = 'post';
  form.action = '/submit';
  form.target = 'target';

  const input = document.createElement('input');
  input.name = 'q';
  input.value = '家居';
  form.appendChild(input);

  document.body.appendChild(form);
  form.submit();
})()
"#,
    )
    .expect("GBK POST form submission should evaluate");

    let handle = vm
        ._context_host
        .borrow()
        .child_browsing_context_handle_by_index(0)
        .expect("test iframe should have a child browsing context");
    let pending = vm
        ._context_host
        .borrow()
        .child_browsing_context_pending_live_navigation_for_test(handle)
        .expect("POST form submit should queue a pending child navigation");
    let crate::native_bridge::ChildBrowsingContextBootstrap::Request(request) = pending else {
        panic!("POST form submit should use request navigation, got {pending:?}");
    };

    assert_eq!(request.url.as_str(), "https://form-gbk-post.test/submit");
    assert_eq!(request.method, "POST");
    assert_eq!(request.body.as_deref(), Some(&b"q=%BC%D2%BE%D3"[..]));
}
#[tokio::test]
async fn iso_2022_jp_get_form_data_url_target_posts_stateful_values() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://iso2022-form-target.test/",
        &loader,
    );

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  globalThis.__iso2022FormMessages = [];
  globalThis.__iso2022FormLoads = [];
  addEventListener('message', event => __iso2022FormMessages.push(event.data));

  const target = document.createElement('iframe');
  target.name = 'target';
  target.onload = () => __iso2022FormLoads.push('load');
  document.body.appendChild(target);

  const form = document.createElement('form');
  form.acceptCharset = 'iso-2022-jp';
  const body = `<body onload="parent.postMessage({
    utf16: document.body.innerText.split('=').pop(),
    iso2022jp: unescape(location.href.split('=').pop())
  }, '*')"><plaintext>`;
  form.action = 'data:text/html;charset=iso-2022-jp,' + escape(body);
  form.target = target.name;

  const input = document.createElement('input');
  input.name = 'utf16';
  input.value = 'ABC~¤•★星🌟星★•¤~XYZ';
  form.appendChild(input);

  document.body.appendChild(form);
  form.submit();
  return 'queued';
})()
"#,
    )
    .expect("ISO-2022-JP data URL form submission should queue");

    let handle = vm
        ._context_host
        .borrow()
        .child_browsing_context_handle_by_index(0)
        .expect("target iframe should have a child browsing context");
    let pending = vm
        ._context_host
        .borrow()
        .child_browsing_context_pending_live_navigation_for_test(handle)
        .expect("form submit should queue target navigation");
    let crate::native_bridge::ChildBrowsingContextBootstrap::Url(url) = pending else {
        panic!("GET form submit should use URL navigation, got {pending:?}");
    };
    assert!(
        url.as_str()
            .starts_with("data:text/html;charset=iso-2022-jp,"),
        "unexpected form target URL: {url}"
    );

    vm.drain_ready_child_frame_task_executor_turns_for_setup(&loader, 128)
        .await
        .expect("form target setup should use only child selected tasks");
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(globalThis.__iso2022FormMessages.length) + ':' + String(globalThis.__iso2022FormLoads.length)",
        "1:2",
        "form target message work should advance",
    )
    .await;

    let result = vm
        .eval("JSON.stringify({loads: globalThis.__iso2022FormLoads, messages: globalThis.__iso2022FormMessages})")
        .expect("ISO-2022-JP form target messages should evaluate");
    assert_eq!(
        result,
        "{\"loads\":[\"load\",\"load\"],\"messages\":[{\"utf16\":\"ABC~&#164;&#8226;★星&#127775;星★&#8226;&#164;~XYZ\",\"iso2022jp\":\"ABC~&#164;&#8226;\\u001b$B!z@1\\u001b(B&#127775;\\u001b$B@1!z\\u001b(B&#8226;&#164;~XYZ\"}]}"
    );
}
#[test]
fn url_like_href_resolution_uses_document_encoding_for_query() {
    let mut vm = new_storage_test_vm("https://href-gbk.test/page.html");
    vm.document_runtime.set_document_character_set("GBK");

    let result = vm
        .eval(
            r#"
(() => {
  const anchor = document.createElement('a');
  anchor.href = '/search?q=家居';
  return anchor.href;
})()
"#,
        )
        .expect("GBK href resolution should evaluate");

    assert_eq!(result, "https://href-gbk.test/search?q=%BC%D2%BE%D3");
}
#[test]
fn url_like_href_resolution_does_not_legacy_encode_fragment_question_mark() {
    let mut vm = new_storage_test_vm("https://href-fragment-gbk.test/page.html");
    vm.document_runtime.set_document_character_set("GBK");

    let result = vm
        .eval(
            r#"
(() => {
  const anchor = document.createElement('a');
  anchor.href = '/search#frag?q=家居';
  return anchor.href;
})()
"#,
        )
        .expect("GBK href fragment resolution should evaluate");

    assert_eq!(
        result,
        "https://href-fragment-gbk.test/search#frag?q=%E5%AE%B6%E5%B1%85"
    );
}
#[tokio::test(flavor = "current_thread")]
async fn formdata_event_appended_entries_are_submitted_to_named_iframe() {
    let server = StaticHttpServer::spawn(1).await;
    let base_url = server.base_url();
    let page_url = base_url.join("page.html").expect("formdata page URL");
    let expected_url = base_url
        .join("common/blank.html?n1=v1&h1=vh1")
        .expect("formdata target URL");
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(page_url.as_str(), &loader);

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const host = document.body;
  globalThis.__formdataSubmitLoads = [];
  const frameName = 'target';
  host.insertAdjacentHTML(
    'afterbegin',
    '<iframe name="' + frameName + '"></iframe>' +
      '<form action="/common/blank.html" target="' + frameName + '">' +
      '<input name=n1 value=v1>' +
      '</form>');
  const form = document.getElementsByName(frameName)[0].nextSibling;
  form.addEventListener('formdata', event => {
    event.formData.append('h1', 'vh1');
  });
  const iframe = form.previousSibling;
  iframe.onload = () => {
    __formdataSubmitLoads.push(iframe.contentWindow.location.href);
  };
  form.submit();
})()
"#,
    )
    .expect("formdata submit setup should evaluate");

    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "__formdataSubmitLoads.join('|')",
        expected_url.as_str(),
        "formdata target navigation should complete",
    )
    .await;

    assert_eq!(
        vm.eval("__formdataSubmitLoads.join('|')")
            .expect("formdata submit load log should evaluate"),
        expected_url.as_str()
    );
    assert_eq!(
        server.finish_targets().await,
        vec!["/common/blank.html?n1=v1&h1=vh1"]
    );
}

#[tokio::test(flavor = "current_thread")]
async fn child_click_uses_pre_dispatch_button_activation_target_after_dom_removal() {
    let server = StaticHttpServer::spawn(1).await;
    let base_url = server.base_url();
    let page_url = base_url
        .join("path/index.html")
        .expect("button child-submit page URL");
    let expected_url = base_url
        .join("path/does_not_exist.html?")
        .expect("button child-submit target URL");
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(page_url.as_str(), &loader);

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  document.body.innerHTML =
    '<iframe name="frame1" id="frame1"></iframe>' +
    '<form id="form1" target="frame1" action="does_not_exist.html">' +
      '<button id="submitbutton" type="submit">' +
        '<span id="outerchild"><span id="innerchild">submit</span></span>' +
      '</button>' +
    '</form>';
  const frame1 = document.getElementById('frame1');
  globalThis.__buttonChildSubmitLoads = [];
  frame1.addEventListener('load', () => {
    __buttonChildSubmitLoads.push(frame1.contentWindow.location.href);
  });
  document.getElementById('submitbutton').addEventListener('click', () => {
    document.getElementById('outerchild').remove();
    document.getElementById('form1').submit();
  });
  document.getElementById('innerchild').click();
})()
"#,
    )
    .expect("button child click submit setup should evaluate");

    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "__buttonChildSubmitLoads.join('|')",
        expected_url.as_str(),
        "button child-submit navigation should complete",
    )
    .await;

    assert_eq!(
        vm.eval("__buttonChildSubmitLoads.join('|')")
            .expect("button child submit load log should evaluate"),
        expected_url.as_str()
    );
    assert_eq!(
        server.finish_targets().await,
        vec!["/path/does_not_exist.html?"]
    );
}

#[tokio::test(flavor = "current_thread")]
async fn submit_button_click_supersedes_programmatic_submit_after_target_change() {
    let server = StaticHttpServer::spawn(1).await;
    let base_url = server.base_url();
    let page_url = base_url
        .join("path/index.html")
        .expect("button double-submit page URL");
    let expected_url = base_url
        .join("path/does_not_exist.html?navigated=1")
        .expect("button double-submit target URL");
    let expected_log = format!("frame2:{expected_url}");
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(page_url.as_str(), &loader);

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  document.body.innerHTML =
    '<iframe name="frame1" id="frame1"></iframe>' +
    '<iframe name="frame2" id="frame2"></iframe>' +
    '<form id="form1" target="frame1" action="does_not_exist.html">' +
      '<input type="hidden" name="navigated" value="1">' +
      '<button id="submitbutton" type="submit">submit</button>' +
    '</form>';
  globalThis.__doubleSubmitLoads = [];
  const frame1 = document.getElementById('frame1');
  const frame2 = document.getElementById('frame2');
  frame1.onload = () => {
    __doubleSubmitLoads.push('frame1:' + frame1.contentWindow.location.href);
  };
  frame2.onload = () => {
    __doubleSubmitLoads.push('frame2:' + frame2.contentWindow.location.href);
  };
  const form = document.getElementById('form1');
  form.addEventListener('click', () => {
    form.submit();
    form.target = 'frame2';
  });
  document.getElementById('submitbutton').click();
})()
"#,
    )
    .expect("button double-submit setup should evaluate");

    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "__doubleSubmitLoads.join('|')",
        &expected_log,
        "button double-submit navigation should complete",
    )
    .await;

    assert_eq!(
        vm.eval("__doubleSubmitLoads.join('|')")
            .expect("button double-submit load log should evaluate"),
        expected_log
    );
    assert_eq!(
        server.finish_targets().await,
        vec!["/path/does_not_exist.html?navigated=1"]
    );
}

#[tokio::test(flavor = "current_thread")]
async fn distinct_forms_keep_distinct_pending_child_target_submissions() {
    let server = StaticHttpServer::spawn(2).await;
    let base_url = server.base_url();
    let page_url = base_url
        .join("path/index.html")
        .expect("parallel form-submit page URL");
    let first_url = base_url
        .join("path/first.html?first=1")
        .expect("first form-submit target URL");
    let second_url = base_url
        .join("path/second.html?second=2")
        .expect("second form-submit target URL");
    let expected_log = format!("frame1:{first_url}|frame2:{second_url}");
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(page_url.as_str(), &loader);

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  document.body.innerHTML =
    '<iframe name="frame1" id="frame1"></iframe>' +
    '<iframe name="frame2" id="frame2"></iframe>' +
    '<form id="form1" target="frame1" action="first.html">' +
      '<input name="first" value="1">' +
    '</form>' +
    '<form id="form2" target="frame2" action="second.html">' +
      '<input name="second" value="2">' +
    '</form>';
  globalThis.__parallelFormLoads = [];
  const frame1 = document.getElementById('frame1');
  const frame2 = document.getElementById('frame2');
  frame1.onload = () => {
    __parallelFormLoads.push('frame1:' + frame1.contentWindow.location.href);
  };
  frame2.onload = () => {
    __parallelFormLoads.push('frame2:' + frame2.contentWindow.location.href);
  };
  document.getElementById('form1').submit();
  document.getElementById('form2').submit();
})()
"#,
    )
    .expect("parallel form submit setup should evaluate");

    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "__parallelFormLoads.slice().sort().join('|')",
        &expected_log,
        "parallel form submissions should complete",
    )
    .await;

    assert_eq!(
        vm.eval("__parallelFormLoads.slice().sort().join('|')")
            .expect("parallel form submit load log should evaluate"),
        expected_log
    );
    let mut request_targets = server.finish_targets().await;
    request_targets.sort();
    assert_eq!(
        request_targets,
        vec!["/path/first.html?first=1", "/path/second.html?second=2"]
    );
}

#[tokio::test(flavor = "current_thread")]
async fn programmatic_form_submit_keeps_successive_distinct_child_targets() {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind multi-target form server");
    let address = listener
        .local_addr()
        .expect("multi-target form server address");
    let server = tokio::spawn(async move {
        let mut requests = Vec::new();
        for _ in 0..3 {
            let (mut stream, _) = listener
                .accept()
                .await
                .expect("accept multi-target form request");
            let mut request = Vec::new();
            let mut chunk = [0_u8; 1024];
            while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                let read = stream
                    .read(&mut chunk)
                    .await
                    .expect("read multi-target form request");
                assert_ne!(read, 0, "multi-target form request closed early");
                request.extend_from_slice(&chunk[..read]);
            }
            let request_line = String::from_utf8_lossy(&request)
                .lines()
                .next()
                .expect("multi-target form request line")
                .to_owned();
            requests.push(request_line);
            let body = "<!doctype html><title>target</title>";
            stream
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .as_bytes(),
                )
                .await
                .expect("write multi-target form response");
        }
        requests
    });

    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let document_url = format!("http://{address}/path/index.html");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(&document_url, &loader);

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  document.body.innerHTML =
    '<iframe name="frame1" id="frame1"></iframe>' +
    '<iframe name="frame2" id="frame2"></iframe>' +
    '<iframe name="frame3" id="frame3"></iframe>' +
    '<form id="form1" action="formaction.html"></form>';
  globalThis.__multiTargetFormLoads = [];
  for (const id of ['frame1', 'frame2', 'frame3']) {
    const frame = document.getElementById(id);
    frame.onload = () => {
      __multiTargetFormLoads.push(id + ':' + frame.contentWindow.location.href);
    };
  }
  const form = document.getElementById('form1');
  form.target = 'frame1';
  form.submit();
  form.target = 'frame2';
  form.submit();
  form.target = 'frame3';
  form.submit();
})()
"#,
    )
    .expect("multi-target form submit setup should evaluate");

    vm.drain_ready_child_frame_task_executor_turns_for_setup(&loader, 128)
        .await
        .expect("form target setup should use only child selected tasks");
    let expected = ["frame1", "frame2", "frame3"]
        .map(|frame| format!("{frame}:http://{address}/path/formaction.html?"))
        .join("|");
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "globalThis.__multiTargetFormLoads.slice().sort().join('|')",
        &expected,
        "all distinct form targets should complete through the wait driver",
    )
    .await;

    assert_eq!(
        vm.eval("__multiTargetFormLoads.slice().sort().join('|')")
            .expect("multi-target form submit load log should evaluate"),
        expected
    );
    let requests = server
        .await
        .expect("multi-target form server should finish");
    assert_eq!(requests.len(), 3);
    assert!(
        requests
            .iter()
            .all(|request| request == "GET /path/formaction.html? HTTP/1.1"),
        "unexpected multi-target form requests: {requests:?}"
    );
}

#[test]
fn live_form_request_submit_ignores_disconnected_form() {
    let mut vm = new_storage_test_vm("https://request-submit-disconnected.test/page.html");

    let result = vm
        .eval(
            r#"
(() => {
  const form = document.createElement('form');
  const submitter = document.createElement('input');
  submitter.type = 'submit';
  form.appendChild(submitter);

  let submitCounter = 0;
  form.addEventListener('submit', event => {
    submitCounter++;
    event.preventDefault();
  });

  form.requestSubmit();
  submitter.click();
  return String(submitCounter);
})()
"#,
        )
        .expect("disconnected form requestSubmit should run");

    assert_eq!(result, "0");
    assert!(
        vm.take_pending_location_navigation_with_seed().is_none(),
        "disconnected form submission must not queue a navigation"
    );
}

#[test]
fn live_form_request_submit_rejects_empty_form_attribute_submitter() {
    let mut vm = new_storage_test_vm("https://request-submit-empty-form-attr.test/page.html");

    let result = vm
        .eval(
            r#"
(() => {
  const parent = document.body || document.documentElement || document;
  const form = document.createElement('form');
  const submitter = document.createElement('input');
  submitter.type = 'submit';
  submitter.setAttribute('form', '');
  form.appendChild(submitter);
  parent.appendChild(form);

  let submitCounter = 0;
  form.addEventListener('submit', event => {
    submitCounter++;
    event.preventDefault();
  });

  let requestSubmitError = 'missing';
  try {
    form.requestSubmit(submitter);
  } catch (error) {
    requestSubmitError = error.name;
  }

  return [
    submitter.form === null,
    requestSubmitError,
    submitCounter
  ].join('|');
})()
"#,
        )
        .expect("empty form attribute submitter should be rejected");

    assert_eq!(result, "true|NotFoundError|0");
    assert!(
        vm.take_pending_location_navigation_with_seed().is_none(),
        "empty form attribute submitter must not queue a navigation"
    );
}

#[test]
fn window_load_task_nested_child_click_invokes_ancestor_button_listener() {
    let mut vm = new_parsed_test_vm(
        "https://real-load-child-click-bubbles.test/",
        r#"
<!doctype html>
<form id=form1>
  <button id=submitbutton type=submit>
    <span id=outerchild>
      <span id=innerchild>submit</span>
    </span>
  </button>
</form>
"#,
    );

    vm.eval(
        r#"
(() => {
  globalThis.__loadClickEvents = [];
  window.addEventListener('load', () => {
    const button = document.getElementById('submitbutton');
    const inner = document.getElementById('innerchild');
    button.onclick = () => {
      globalThis.__loadClickEvents.push('property');
    };
    button.addEventListener('click', event => {
      globalThis.__loadClickEvents.push([
        event.target === inner,
        event.currentTarget === button,
        event.bubbles
      ].join(':'));
      event.preventDefault();
    });
    inner.click();
  });
})()
"#,
    )
    .expect("load click setup should evaluate");

    vm.dispatch_window_load_event()
        .expect("window load should dispatch nested click");

    let result = vm
        .eval("globalThis.__loadClickEvents.join('|')")
        .expect("load click events should be readable");

    assert_eq!(result, "property|true:true:true");
}
#[test]
fn button_activation_respects_wpt_event_cancellation_slice() {
    let mut vm = new_storage_test_vm("https://button-events-slice.test/path/index.html");

    let result = vm
        .eval(
            r#"
(() => {
  const parent = document.body || document.documentElement || document;
  const form = document.createElement('form');
  form.name = 'fm1';
  form.action = '/submit';
  const button = document.createElement('button');
  button.id = 'btn';
  form.appendChild(button);
  parent.appendChild(form);
  const out = [];

  form.onsubmit = event => {
    out.push(`submit:${button.type}`);
    event.preventDefault();
  };
  button.type = 'submit';
  button.click();

  form.onreset = event => {
    out.push(`reset:${button.type}`);
    event.preventDefault();
  };
  button.type = 'reset';
  button.click();

  form.onsubmit = () => out.push('bad-submit');
  form.onreset = () => out.push('bad-reset');
  button.type = 'button';
  button.click();

  form.onsubmit = event => {
    out.push(`dynamic-submit:${button.type}`);
    event.preventDefault();
  };
  button.onclick = () => { button.type = 'submit'; };
  button.type = 'button';
  button.click();

  form.onreset = event => {
    out.push(`dynamic-reset:${button.type}`);
    event.preventDefault();
  };
  button.onclick = () => { button.type = 'reset'; };
  button.type = 'button';
  button.click();

  return out.join('|');
})()
"#,
        )
        .expect("button activation WPT slice should evaluate");

    assert_eq!(
        result,
        "submit:submit|reset:reset|dynamic-submit:submit|dynamic-reset:reset"
    );
    assert!(
        vm.take_pending_location_navigation_with_seed().is_none(),
        "canceled or non-submit button activation must not queue navigation"
    );
}

#[test]
fn child_button_activation_self_submit_dispatches_iframe_load() {
    let mut vm = new_storage_test_vm("https://button-child-self-submit.test/path/page.html");

    vm.eval(
        r#"
(() => {
  globalThis.__childButtonSelfSubmitLoads = [];
  const iframe = document.createElement("iframe");
  (document.body || document.documentElement || document).appendChild(iframe);
  iframe.contentDocument.body.innerHTML =
    '<form action="about:blank"><button id="submit">Submit</button></form>';
  iframe.contentDocument.querySelector("form").addEventListener("submit", () => {
    parent.__childButtonSelfSubmitLoads.push("submit");
  });
})()
"#,
    )
    .expect("child button self-submit setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();

    vm.eval(
        r#"
(() => {
  const iframe = document.querySelector("iframe");
  iframe.onload = () => {
    __childButtonSelfSubmitLoads.push("load");
  };
  iframe.contentDocument.getElementById("submit").click();
})()
"#,
    )
    .expect("child button self-submit click should evaluate");
    let handle = vm
        ._context_host
        .borrow()
        .child_browsing_context_handle_by_index(0)
        .expect("test iframe should have a child browsing context");
    let pending = vm
        ._context_host
        .borrow()
        .child_browsing_context_pending_live_navigation_for_test(handle)
        .expect("child self-submit should queue a pending child navigation");
    let crate::native_bridge::ChildBrowsingContextBootstrap::Url(url) = pending else {
        panic!("child self-submit should use URL navigation, got {pending:?}");
    };
    assert_eq!(url.as_str(), "about:blank?");
    vm.drain_pending_child_frame_work_for_test();

    assert_eq!(
        vm.eval("__childButtonSelfSubmitLoads.join('|')")
            .expect("child button self-submit load log should evaluate"),
        "submit|load"
    );
}
#[test]
fn anchor_click_queues_pending_top_level_location_navigation() {
    let mut vm = new_storage_test_vm("https://anchor-click-navigation.test/path/index.html");

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const anchor = document.createElement('a');
  anchor.href = '/next?from=anchor#frag';
  document.body.appendChild(anchor);
  anchor.click();
})()
"#,
    )
    .expect("anchor click should execute");

    let pending = vm
        .take_pending_location_navigation_with_seed()
        .expect("anchor click should queue a pending location navigation");
    assert_eq!(
        pending.url.as_str(),
        "https://anchor-click-navigation.test/next?from=anchor#frag"
    );
    assert!(
        pending.entry_seed.is_none(),
        "plain anchor click should not synthesize a history seed"
    );
}

#[test]
fn taking_protocol_handoff_location_navigation_restores_source_location() {
    let mut vm = new_storage_test_vm("https://anchor-click-navigation.test/path/index.html");

    let assigned_path = vm
        .eval(
            r#"
(() => {
  location.assign('/download');
  return location.pathname;
})()
"#,
        )
        .expect("location assignment should evaluate");
    assert_eq!(assigned_path, "/download");

    let pending_url = vm
        .take_pending_document_location_navigation()
        .map(|pending| pending.url)
        .expect("location assignment should queue a protocol-visible navigation");
    assert_eq!(
        pending_url.as_str(),
        "https://anchor-click-navigation.test/download"
    );

    let restored_path = vm
        .eval("location.pathname")
        .expect("restored location should evaluate");
    assert_eq!(restored_path, "/path/index.html");
}

#[test]
fn anchor_same_document_fragment_click_does_not_queue_top_level_navigation() {
    let mut vm = new_storage_test_vm("https://anchor-fragment.test/path/index.html");

    vm.eval(
        r##"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const target = document.createElement('section');
  target.id = 'target';
  const anchor = document.createElement('a');
  anchor.href = '#target';
  document.body.append(anchor, target);
  anchor.click();
})()
"##,
    )
    .expect("same-document fragment anchor click should execute");

    assert!(
        vm.take_pending_location_navigation_with_seed().is_none(),
        "same-document fragment anchor clicks must not queue a top-level reload"
    );
}
#[test]
fn anchor_top_and_parent_targets_queue_plain_top_level_navigation() {
    for target in ["_top", "_parent", "_ToP", "_PaReNt", "_SeLf"] {
        let mut vm = new_storage_test_vm("https://anchor-target-navigation.test/path/index.html");

        vm.eval(&format!(
            r#"
(() => {{
  if (!document.documentElement) {{
    document.appendChild(document.createElement('html'));
  }}
  if (!document.body) {{
    document.documentElement.appendChild(document.createElement('body'));
  }}
  const anchor = document.createElement('a');
  anchor.href = '/next?target={target}#frag';
  anchor.target = '{target}';
  document.body.appendChild(anchor);
  anchor.click();
}})()
"#
        ))
        .expect("anchor click should execute");

        let pending = vm
            .take_pending_location_navigation_with_seed()
            .expect("targeted anchor click should queue a pending location navigation");
        assert_eq!(
            pending.url.as_str(),
            format!("https://anchor-target-navigation.test/next?target={target}#frag")
        );
        assert!(
            pending.entry_seed.is_none(),
            "{target} anchor click should not synthesize a history seed"
        );
    }
}
#[cfg(feature = "devtools")]
#[test]
fn anchor_download_click_returns_pending_download_without_navigation() {
    let mut vm = new_parsed_test_vm(
        "https://anchor-download-navigation.test/path/index.html",
        r#"<html><body>
            <a href="/download.txt" download="saved.txt">download</a>
        </body></html>"#,
    );
    vm.eval(
        r#"
(() => {
  document.querySelector('a').focus();
})()
"#,
    )
    .expect("anchor focus should succeed");

    let outcome = vm
        .dispatch_key_event("keydown", "Enter", "Enter", "", 0, false, false)
        .expect("keydown Enter should dispatch");
    assert!(outcome.handled);
    let pending_download = outcome
        .pending_download
        .expect("download anchor activation should return a pending download activation");
    assert_eq!(
        pending_download.url,
        "https://anchor-download-navigation.test/download.txt"
    );
    assert_eq!(
        pending_download.suggested_filename.as_deref(),
        Some("saved.txt")
    );
    assert!(
        vm.take_pending_location_navigation_with_seed().is_none(),
        "download anchor click should not queue a pending location navigation"
    );
}

#[test]
fn anchor_download_synthetic_click_records_pending_download_without_navigation() {
    let mut vm = new_parsed_test_vm(
        "https://anchor-download-synthetic-click.test/path/index.html",
        r#"<html><body>
            <a id="download_link" href="/download.txt" download="saved.txt">download</a>
        </body></html>"#,
    );

    vm.eval("download_link.click(); 'done'")
        .expect("synthetic anchor click should execute");

    let pending_downloads = vm.take_pending_download_activations();
    assert_eq!(pending_downloads.len(), 1);
    assert_eq!(
        pending_downloads[0].url,
        "https://anchor-download-synthetic-click.test/download.txt"
    );
    assert_eq!(
        pending_downloads[0].suggested_filename.as_deref(),
        Some("saved.txt")
    );
    assert!(
        vm.take_pending_location_navigation_with_seed().is_none(),
        "download anchor synthetic click should not queue a pending location navigation"
    );
}

#[cfg(feature = "devtools")]
#[test]
fn trusted_alt_click_downloads_an_anchor_without_a_download_attribute() {
    let mut vm = new_rendered_test_vm(
        "https://anchor-alt-download.test/path/index.html",
        r#"<!doctype html><html><head><style>
            body { margin: 0; }
            #download_link { display: block; width: 100px; height: 100px; }
        </style></head><body>
            <a id="download_link" href="/download.txt">download</a>
        </body></html>"#,
    );

    vm.publish_layout_for_test()
        .expect("publish geometry before coordinate input");

    vm.dispatch_mouse_input(
        20.0,
        20.0,
        "mousedown",
        0,
        None,
        1,
        0.0,
        0.0,
        crate::runtime::RendererPointerEventProperties::default(),
        1,
        false,
        MouseDispatchCompletion::FinishTurn,
    )
    .expect("alt mousedown should dispatch");
    let outcome = vm
        .dispatch_mouse_input(
            20.0,
            20.0,
            "mouseup",
            0,
            None,
            1,
            0.0,
            0.0,
            crate::runtime::RendererPointerEventProperties::default(),
            1,
            false,
            MouseDispatchCompletion::FinishTurn,
        )
        .expect("alt mouseup should dispatch");

    let pending_download = outcome
        .pending_download
        .expect("trusted alt click should request a download");
    assert_eq!(
        pending_download.url,
        "https://anchor-alt-download.test/download.txt"
    );
    assert!(pending_download.suggested_filename.is_none());
    assert!(vm.take_pending_location_navigation_with_seed().is_none());
    assert!(vm.take_pending_popup_activations().is_empty());
}

#[cfg(feature = "devtools")]
#[test]
fn alt_input_does_not_turn_window_open_into_a_download_or_background_popup() {
    let mut vm = new_storage_test_vm("https://alt-window-open.test/path/index.html");
    vm.eval(
        r#"const html = document.createElement('html');
        const body = document.createElement('body');
        body.style.margin = '0';
        const button = document.createElement('button');
        button.style.cssText = 'display:block;width:100px;height:100px';
        button.addEventListener('click', () => window.open('/target', '_blank'));
        body.appendChild(button);
        html.appendChild(body);
        document.appendChild(html);
        'installed'"#,
    )
    .expect("Alt window.open fixture should initialize");

    vm.publish_layout_for_test()
        .expect("publish geometry before coordinate input");

    vm.dispatch_mouse_input(
        20.0,
        20.0,
        "mousedown",
        0,
        None,
        1,
        0.0,
        0.0,
        crate::runtime::RendererPointerEventProperties::default(),
        1,
        false,
        MouseDispatchCompletion::FinishTurn,
    )
    .expect("Alt mousedown should dispatch");
    let outcome = vm
        .dispatch_mouse_input(
            20.0,
            20.0,
            "mouseup",
            0,
            None,
            1,
            0.0,
            0.0,
            crate::runtime::RendererPointerEventProperties::default(),
            1,
            false,
            MouseDispatchCompletion::FinishTurn,
        )
        .expect("Alt mouseup should dispatch");

    assert!(outcome.pending_download.is_none());
    let popups = vm.take_pending_popup_activations();
    assert_eq!(popups.len(), 1);
    assert_eq!(
        popups[0].disposition(),
        crate::RendererPopupDisposition::Foreground
    );
}

#[cfg(feature = "devtools")]
#[test]
fn window_open_in_click_listener_uses_current_input_event() {
    #[cfg(target_os = "macos")]
    let (platform_modifier, synthetic_modifier) = (4, "metaKey: true");
    #[cfg(not(target_os = "macos"))]
    let (platform_modifier, synthetic_modifier) = (2, "ctrlKey: true");

    let mut trusted = new_storage_test_vm("https://window-open-input-policy.test/path/index.html");
    trusted
        .eval(
            r#"
(() => {
  const html = document.createElement('html');
  const body = document.createElement('body');
  body.style.margin = '0';
  const button = document.createElement('button');
  button.id = 'go';
  button.type = 'button';
  button.style.cssText = 'display:block;width:100px;height:100px';
  button.onclick = () => window.open('/trusted', '_blank');
  body.appendChild(button);
  html.appendChild(body);
  document.appendChild(html);
})()
"#,
        )
        .expect("trusted window.open fixture should initialize");

    trusted
        .publish_layout_for_test()
        .expect("publish geometry before coordinate input");
    trusted
        .dispatch_mouse_input(
            20.0,
            20.0,
            "mousedown",
            0,
            None,
            1,
            0.0,
            0.0,
            crate::runtime::RendererPointerEventProperties::default(),
            platform_modifier,
            false,
            MouseDispatchCompletion::FinishTurn,
        )
        .expect("new-tab-modified mousedown should dispatch");
    trusted
        .dispatch_mouse_input(
            20.0,
            20.0,
            "mouseup",
            0,
            None,
            1,
            0.0,
            0.0,
            crate::runtime::RendererPointerEventProperties::default(),
            platform_modifier,
            false,
            MouseDispatchCompletion::FinishTurn,
        )
        .expect("new-tab-modified mouseup should dispatch");
    let trusted_popups = trusted.take_pending_popup_activations();
    assert_eq!(trusted_popups.len(), 1);
    assert_eq!(
        trusted_popups[0].disposition(),
        crate::RendererPopupDisposition::Background
    );

    let mut synthetic =
        new_storage_test_vm("https://window-open-synthetic-policy.test/path/index.html");
    synthetic
        .eval(
            r#"
(() => {
  const html = document.createElement('html');
  const body = document.createElement('body');
  const button = document.createElement('button');
  button.id = 'go';
  button.type = 'button';
  button.onclick = () => window.open('/synthetic', '_blank');
  body.appendChild(button);
  html.appendChild(body);
  document.appendChild(html);
})()
"#,
        )
        .expect("synthetic window.open fixture should initialize");
    synthetic
        .eval(&format!(
            "go.dispatchEvent(new MouseEvent('click', {{ button: 0, {synthetic_modifier} }})); 'done'"
        ))
        .expect("synthetic modified click should dispatch");
    let synthetic_popups = synthetic.take_pending_popup_activations();
    assert_eq!(synthetic_popups.len(), 1);
    assert_eq!(
        synthetic_popups[0].disposition(),
        crate::RendererPopupDisposition::Foreground,
        "a synthesized modifier cannot create a tab-under"
    );
}

#[cfg(feature = "devtools")]
#[test]
fn current_mouseup_input_covers_pointer_mouse_click_and_microtask_callbacks() {
    #[cfg(target_os = "macos")]
    let platform_modifier = 4;
    #[cfg(not(target_os = "macos"))]
    let platform_modifier = 2;

    let mut vm = new_storage_test_vm("https://window-open-input-scope.test/path/index.html");
    vm.eval(
        r#"
(() => {
  const html = document.createElement('html');
  const body = document.createElement('body');
  body.style.margin = '0';
  const button = document.createElement('button');
  button.style.cssText = 'display:block;width:100px;height:100px';
  const nested = document.createElement('button');
  nested.addEventListener('click', () => window.open('/nested-click', '_blank'));
  button.addEventListener('pointerup', () => window.open('/pointerup', '_blank'));
  button.addEventListener('mouseup', () => window.open('/mouseup', '_blank'));
  button.addEventListener('click', () => {
    window.open('/click', '_blank');
    nested.click();
    Promise.resolve().then(() => window.open('/microtask', '_blank'));
  });
  body.append(button, nested);
  html.appendChild(body);
  document.appendChild(html);
})()
"#,
    )
    .expect("current input scope fixture should initialize");

    vm.publish_layout_for_test()
        .expect("publish geometry before coordinate input");

    vm.dispatch_mouse_input(
        20.0,
        20.0,
        "mousedown",
        0,
        None,
        1,
        0.0,
        0.0,
        crate::runtime::RendererPointerEventProperties::default(),
        platform_modifier,
        false,
        MouseDispatchCompletion::FinishTurn,
    )
    .expect("new-tab-modified mousedown should dispatch");
    vm.dispatch_mouse_input(
        20.0,
        20.0,
        "mouseup",
        0,
        None,
        1,
        0.0,
        0.0,
        crate::runtime::RendererPointerEventProperties::default(),
        platform_modifier,
        false,
        MouseDispatchCompletion::FinishTurn,
    )
    .expect("new-tab-modified mouseup should dispatch");

    let popups = vm.take_pending_popup_activations();
    assert_eq!(
        popups.iter().map(|popup| popup.url()).collect::<Vec<_>>(),
        vec![
            "https://window-open-input-scope.test/pointerup",
            "https://window-open-input-scope.test/mouseup",
            "https://window-open-input-scope.test/click",
            "https://window-open-input-scope.test/nested-click",
            "https://window-open-input-scope.test/microtask",
        ]
    );
    assert!(
        popups
            .iter()
            .all(|popup| { popup.disposition() == crate::RendererPopupDisposition::Background })
    );

    vm.eval("window.open('/after-input', '_blank'); 'done'")
        .expect("post-input window.open should evaluate");
    let after_input = vm.take_pending_popup_activations();
    assert_eq!(after_input.len(), 1);
    assert_eq!(
        after_input[0].disposition(),
        crate::RendererPopupDisposition::Foreground,
        "the real input policy must be restored after its dispatch turn"
    );
}

#[cfg(feature = "devtools")]
#[test]
fn middle_auxclick_runs_the_anchor_default_action_in_the_background() {
    let mut vm = new_storage_test_vm("https://middle-auxclick.test/path/index.html");
    vm.eval(
        r#"const html = document.createElement('html');
        const body = document.createElement('body');
        body.style.margin = '0';
        const link = document.createElement('a');
        link.href = '/anchor-target';
        link.style.cssText = 'display:block;width:100px;height:100px';
        body.appendChild(link);
        html.appendChild(body);
        document.appendChild(html);
        window.__auxclickEvents = [];
        link.addEventListener('auxclick', event => {
            __auxclickEvents.push(`${event.type}:${event.button}:${event.isTrusted}`);
            if (event.button === 1) window.open('/listener-target', '_blank');
        }); 'installed'"#,
    )
    .expect("auxclick listener should install");

    vm.publish_layout_for_test()
        .expect("publish geometry before coordinate input");

    vm.dispatch_mouse_event_at_point(20.0, 20.0, "mousedown", 1, None, 0.0, 0.0)
        .expect("middle mousedown should dispatch");
    let outcome = vm
        .dispatch_mouse_event_at_point(20.0, 20.0, "mouseup", 1, None, 0.0, 0.0)
        .expect("middle mouseup should dispatch");
    assert!(outcome.handled);
    assert!(!outcome.triggered_top_level_navigation);
    assert_eq!(
        vm.eval("__auxclickEvents.join('|')")
            .expect("auxclick event log should evaluate"),
        "auxclick:1:true"
    );

    let popups = vm.take_pending_popup_activations();
    assert_eq!(
        popups.iter().map(|popup| popup.url()).collect::<Vec<_>>(),
        vec![
            "https://middle-auxclick.test/listener-target",
            "https://middle-auxclick.test/anchor-target",
        ]
    );
    assert!(
        popups
            .iter()
            .all(|popup| { popup.disposition() == crate::RendererPopupDisposition::Background })
    );
    assert!(vm.take_pending_location_navigation_with_seed().is_none());
}

#[cfg(feature = "devtools")]
#[test]
fn canceling_middle_auxclick_suppresses_the_anchor_default_action() {
    let mut vm = new_storage_test_vm("https://middle-auxclick-canceled.test/path/index.html");
    vm.eval(
        r#"const html = document.createElement('html');
        const body = document.createElement('body');
        body.style.margin = '0';
        const link = document.createElement('a');
        link.href = '/anchor-target';
        link.style.cssText = 'display:block;width:100px;height:100px';
        link.addEventListener('auxclick', event => event.preventDefault());
        body.appendChild(link);
        html.appendChild(body);
        document.appendChild(html);
        'installed'"#,
    )
    .expect("canceling auxclick listener should install");

    vm.publish_layout_for_test()
        .expect("publish geometry before coordinate input");

    vm.dispatch_mouse_event_at_point(20.0, 20.0, "mousedown", 1, None, 0.0, 0.0)
        .expect("middle mousedown should dispatch");
    vm.dispatch_mouse_event_at_point(20.0, 20.0, "mouseup", 1, None, 0.0, 0.0)
        .expect("middle mouseup should dispatch");

    assert!(vm.take_pending_popup_activations().is_empty());
    assert!(vm.take_pending_location_navigation_with_seed().is_none());
}

#[cfg(feature = "devtools")]
#[test]
fn enter_key_window_open_inherits_the_real_input_modifiers() {
    #[cfg(target_os = "macos")]
    let platform_modifier = 4;
    #[cfg(not(target_os = "macos"))]
    let platform_modifier = 2;

    let mut vm = new_storage_test_vm("https://enter-window-open.test/path/index.html");
    vm.eval(
        r#"const html = document.createElement('html');
            const body = document.createElement('body');
            const button = document.createElement('button');
            body.appendChild(button);
            html.appendChild(body);
            document.appendChild(html);
            button.addEventListener('click', () => window.open('/target', '_blank'));
            button.focus();
            'installed'"#,
    )
    .expect("Enter activation fixture should initialize");

    vm.dispatch_key_event(
        "keydown",
        "Enter",
        "Enter",
        "",
        platform_modifier,
        false,
        false,
    )
    .expect("new-tab-modified Enter should dispatch");

    let popups = vm.take_pending_popup_activations();
    assert_eq!(popups.len(), 1);
    assert_eq!(
        popups[0].disposition(),
        crate::RendererPopupDisposition::Background
    );
}

#[cfg(feature = "devtools")]
#[test]
fn keyboard_activation_click_preserves_modifiers() {
    let mut vm = new_parsed_test_vm(
        "https://keyboard-activation-modifiers.test/path/index.html",
        r#"<html><body>
            <input id="box" type="checkbox">
            <button id="button" type="button">Run</button>
        </body></html>"#,
    );
    vm.eval(
        r#"
(() => {
  window.__clickLog = [];
  for (const id of ['box', 'button']) {
    document.getElementById(id).addEventListener('click', event => {
      __clickLog.push(`${id}:${event.detail}:${event.ctrlKey}:${event.shiftKey}:${event.altKey}:${event.metaKey}`);
    });
  }
  document.getElementById('box').focus();
})()
"#,
    )
    .expect("keyboard activation setup should evaluate");

    const CTRL_SHIFT_MODIFIERS: u8 = 2 | 8;
    vm.dispatch_key_event(
        "keydown",
        " ",
        "Space",
        "",
        CTRL_SHIFT_MODIFIERS,
        false,
        false,
    )
    .expect("space keydown should dispatch");
    let checkbox_outcome = vm
        .dispatch_key_event(
            "keyup",
            " ",
            "Space",
            "",
            CTRL_SHIFT_MODIFIERS,
            false,
            false,
        )
        .expect("space keyup should dispatch");
    assert!(checkbox_outcome.handled);

    vm.eval("document.getElementById('button').focus()")
        .expect("button focus should evaluate");
    let button_outcome = vm
        .dispatch_key_event(
            "keydown",
            "Enter",
            "Enter",
            "",
            CTRL_SHIFT_MODIFIERS,
            false,
            false,
        )
        .expect("enter keydown should dispatch");
    assert!(button_outcome.handled);

    let result = vm
        .eval("`${document.getElementById('box').checked}|${__clickLog.join('|')}`")
        .expect("keyboard activation modifier probe should evaluate");

    assert_eq!(
        result,
        "true|box:0:true:true:false:false|button:0:true:true:false:false"
    );
}

#[cfg(feature = "devtools")]
#[test]
fn image_submit_click_coordinates_use_live_layout_geometry() {
    let mut vm = new_rendered_test_vm(
        "https://image-submit-coordinates.test/path/index.html",
        r#"<!doctype html><html><head><style>
            body { margin: 0; }
            #photo {
                position: absolute;
                left: 100px;
                top: 50px;
                width: 80px;
                height: 40px;
                border: 0;
                padding: 0;
            }
        </style></head><body>
            <form id="form"><input id="photo" type="image" name="photo"></form>
        </body></html>"#,
    );
    vm.eval(
        r#"
const form = document.getElementById('form');
form.addEventListener('submit', event => {
  event.preventDefault();
  globalThis.__imageSubmitEntries = JSON.stringify(
    Array.from(new FormData(form, event.submitter))
  );
});
"#,
    )
    .expect("image submit coordinate fixture should initialize");

    vm.publish_layout_for_test()
        .expect("publish geometry before coordinate input");

    vm.dispatch_mouse_event_at_point(125.4, 68.6, "mousedown", 0, None, 0.0, 0.0)
        .expect("image submitter mousedown should dispatch");
    let outcome = vm
        .dispatch_mouse_event_at_point(125.4, 68.6, "mouseup", 0, None, 0.0, 0.0)
        .expect("image submitter mouseup should dispatch");
    assert!(outcome.handled);

    let entries = vm
        .eval("globalThis.__imageSubmitEntries")
        .expect("image submit coordinate entries should evaluate");
    assert_eq!(entries, r#"[["photo.x","25"],["photo.y","19"]]"#);
}

#[cfg(feature = "devtools")]
#[test]
fn button_click_listener_window_open_self_reports_top_level_navigation() {
    let mut vm = new_rendered_test_vm(
        "https://button-open-self-outcome.test/path/index.html",
        r#"<html><body>
            <button id="go" type="button" onclick="window.open('/next', '_self')">go</button>
        </body></html>"#,
    );

    vm.publish_layout_for_test()
        .expect("publish geometry before coordinate input");

    vm.dispatch_mouse_event_at_point(20.0, 20.0, "mousedown", 0, None, 0.0, 0.0)
        .expect("button mousedown should dispatch");
    let outcome = vm
        .dispatch_mouse_event_at_point(20.0, 20.0, "mouseup", 0, None, 0.0, 0.0)
        .expect("button mouseup should dispatch");

    assert!(outcome.handled);
    assert!(
        outcome.triggered_top_level_navigation,
        "click listener window.open(_self) must be reported to protocol input completion"
    );
    let pending = vm
        .take_pending_location_navigation_with_seed()
        .expect("window.open(_self) should queue a top-level navigation");
    assert_eq!(
        pending.url.as_str(),
        "https://button-open-self-outcome.test/next"
    );
}

#[test]
fn cross_port_anchor_click_dispatches_non_interceptable_navigate_event() {
    let mut vm = new_storage_test_vm("http://127.0.0.1:8000/page.html");

    let result = vm
        .eval(
            r#"
if (!document.documentElement) {
  document.appendChild(document.createElement('html'));
}
if (!document.body) {
  document.documentElement.appendChild(document.createElement('body'));
}
const anchor = document.createElement('a');
anchor.href = 'http://127.0.0.1:8800/';
document.body.appendChild(anchor);
let seen = null;
navigation.onnavigate = event => {
  seen = [
    event.navigationType,
    event.canIntercept,
    event.destination.sameDocument,
    event.sourceElement === anchor
  ].join('|');
  event.preventDefault();
};
anchor.click();
seen
"#,
        )
        .expect("cross-port anchor navigate event probe should evaluate");

    assert_eq!(result, "push|false|false|true");
    assert!(
        vm.take_pending_location_navigation_with_seed().is_none(),
        "prevented cross-port anchor navigate event should not queue a location navigation"
    );
}

#[cfg(feature = "devtools")]
#[test]
fn file_input_click_returns_pending_file_chooser_activation() {
    const FILE_INPUT_HIT_X: f64 = 20.0;
    const FILE_INPUT_HIT_Y: f64 = 20.0;

    let mut vm = new_rendered_test_vm(
        "https://file-input-click.test/path/index.html",
        r#"<html><body>
            <input id="picker" type="file" multiple>
        </body></html>"#,
    );
    let lifecycle = crate::runtime::RendererDocumentLifecycleJournalHandle::new_initial(
        crate::runtime::PageId::new_for_testing(91),
    );
    let source_document = lifecycle.identity();
    vm.set_root_document_lifecycle(lifecycle);

    vm.publish_layout_for_test()
        .expect("publish geometry before coordinate input");
    vm.dispatch_mouse_event_at_point(
        FILE_INPUT_HIT_X,
        FILE_INPUT_HIT_Y,
        "mousedown",
        0,
        None,
        0.0,
        0.0,
    )
    .expect("file input mousedown should dispatch");
    let outcome = vm
        .dispatch_mouse_event_at_point(
            FILE_INPUT_HIT_X,
            FILE_INPUT_HIT_Y,
            "mouseup",
            0,
            None,
            0.0,
            0.0,
        )
        .expect("file input mouseup should dispatch");
    assert!(outcome.handled);
    let file_chooser = outcome
        .pending_file_chooser
        .expect("file input activation should queue a pending file chooser activation");
    assert_eq!(file_chooser.source_document(), source_document);
    assert_eq!(file_chooser.source_frame_id(), None);
    assert_eq!(file_chooser.backend_node_id(), 0);
    assert!(file_chooser.node_id.is_some());
    assert!(file_chooser.allow_multiple());
}

#[test]
fn file_input_click_document_open_matches_chromium_activation_state() {
    let cases = [
        ("file", "", "file", false, Some(false)),
        ("file", "picker.type = 'text';", "text", false, None),
        ("file", "picker.multiple = true;", "file", true, Some(true)),
        ("text", "picker.type = 'file';", "file", false, Some(false)),
    ];

    for (index, (initial_type, mutation, expected_type, expected_multiple, expected_chooser)) in
        cases.into_iter().enumerate()
    {
        let mut vm = new_parsed_test_vm(
            "https://file-input-document-open.test/path/index.html",
            &format!(r#"<html><body><input id="picker" type="{initial_type}"></body></html>"#),
        );
        let lifecycle = crate::runtime::RendererDocumentLifecycleJournalHandle::new_initial(
            crate::runtime::PageId::new_for_testing(93 + index as u64),
        );
        let source_document = lifecycle.identity();
        vm.set_root_document_lifecycle(lifecycle.clone());
        let picker_handle = vm
            .document_runtime
            .get_element_by_id("picker")
            .expect("source file input should exist");

        let retained_state = vm
            .eval(&format!(
            r#"
const picker = document.getElementById('picker');
picker.addEventListener('click', () => {{
  {mutation}
  document.open();
  document.write('<!doctype html><input id="replacement" type="file">');
  document.close();
}});
picker.click();
`${{picker.type}}|${{picker.multiple}}|${{picker.isConnected}}|${{document.getElementById('replacement') instanceof HTMLInputElement}}`
"#
        ))
            .expect("file input listener should replace the Document during activation");

        assert_eq!(
            retained_state,
            format!("{expected_type}|{expected_multiple}|false|true"),
            "the source wrapper must still address the detached source element"
        );

        assert_ne!(
            lifecycle.identity(),
            source_document,
            "the listener must replace the Document before the default action finishes"
        );
        let retained_picker = vm
            .document_runtime
            .dom_host()
            .node(picker_handle)
            .and_then(crate::dom::native::Node::as_element)
            .expect("the detached source input should retain its native node identity");
        assert!(retained_picker.is_html_input());
        assert_eq!(retained_picker.input_type().as_ref(), expected_type);
        assert_eq!(
            retained_picker.attribute("multiple").is_some(),
            expected_multiple
        );
        assert!(!vm.document_runtime.dom_host().is_connected(picker_handle));
        let replacement_handle = vm
            .document_runtime
            .get_element_by_id("replacement")
            .expect("replacement input should exist");
        assert_ne!(replacement_handle, picker_handle);
        assert!(replacement_handle.index() > picker_handle.index());

        let activations = vm.take_pending_file_chooser_activations();
        match expected_chooser {
            Some(allow_multiple) => {
                assert_eq!(activations.len(), 1);
                let activation = &activations[0];
                assert_eq!(activation.source_document(), source_document);
                assert_eq!(activation.source_frame_id(), None);
                assert_eq!(activation.node_id, Some(picker_handle));
                assert!(
                    activation.backend_node_id() >= moli_page_types::RENDERER_BACKEND_NODE_ID_START,
                    "the producer must freeze a renderer backend id before document.open() \
                     retires the source Document"
                );
                assert_eq!(activation.allow_multiple(), allow_multiple);
            }
            None => assert!(
                activations.is_empty(),
                "changing the activated element away from type=file must cancel the chooser"
            ),
        }
    }
}

#[cfg(feature = "devtools")]
#[test]
fn webdriver_bidi_file_prompt_handler_dispatches_trusted_cancel_without_pending_chooser() {
    let mut vm = new_parsed_test_vm(
        "https://file-input-bidi-cancel.test/path/index.html",
        r#"<html><body></body></html>"#,
    );
    let message = serde_json::json!({
        "id": 7,
        "method": "Runtime.evaluate",
        "params": {
            "expression": r#"
(() => {
  const picker = document.createElement('input');
  picker.type = 'file';
  let trusted = 'missing';
  picker.addEventListener('cancel', event => {
    trusted = String(event.isTrusted);
  });
  document.body.appendChild(picker);
  picker.click();
  return trusted;
})()
"#,
            "awaitPromise": false,
            "returnByValue": true,
            "userGesture": true,
            "__moliWebDriverBidiFilePromptHandler": "accept"
        }
    });
    let messages = vm
        .dispatch_inspector_protocol_message(&message.to_string())
        .expect("Runtime.evaluate with BiDi file handler should dispatch");
    let response = messages
        .iter()
        .find(|message| message["id"] == serde_json::json!(7))
        .expect("Runtime.evaluate response");
    assert_eq!(
        response["result"]["result"]["value"],
        serde_json::json!("true")
    );
    assert!(
        vm.take_pending_file_chooser_activations().is_empty(),
        "auto-canceled BiDi file prompt must not leave a pending chooser"
    );
}

#[cfg(feature = "devtools")]
#[test]
fn label_click_for_file_input_returns_pending_file_chooser_activation() {
    const LABEL_HIT_X: f64 = 20.0;
    const LABEL_HIT_Y: f64 = 20.0;

    let mut vm = new_rendered_test_vm(
        "https://file-label-click.test/path/index.html",
        r#"<html><body>
            <label for="picker" style="display:block;width:120px;height:40px">Choose file</label>
            <input id="picker" type="file" multiple style="display:block;margin-top:20px">
        </body></html>"#,
    );
    let lifecycle = crate::runtime::RendererDocumentLifecycleJournalHandle::new_initial(
        crate::runtime::PageId::new_for_testing(92),
    );
    let source_document = lifecycle.identity();
    vm.set_root_document_lifecycle(lifecycle);

    vm.publish_layout_for_test()
        .expect("publish geometry before coordinate input");
    vm.dispatch_mouse_event_at_point(LABEL_HIT_X, LABEL_HIT_Y, "mousedown", 0, None, 0.0, 0.0)
        .expect("label mousedown should dispatch");
    let outcome = vm
        .dispatch_mouse_event_at_point(LABEL_HIT_X, LABEL_HIT_Y, "mouseup", 0, None, 0.0, 0.0)
        .expect("label mouseup should dispatch");

    assert!(outcome.handled);
    let file_chooser = outcome
        .pending_file_chooser
        .expect("label activation should propagate the file input chooser");
    assert_eq!(file_chooser.source_document(), source_document);
    assert_eq!(file_chooser.source_frame_id(), None);
    assert_eq!(file_chooser.backend_node_id(), 0);
    assert!(file_chooser.node_id.is_some());
    assert!(file_chooser.allow_multiple());
}

#[tokio::test]
async fn summary_activation_toggles_details_and_queues_toggle_event() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://summary-activation.test/",
        &loader,
    );

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const details = document.createElement('details');
  const summary = document.createElement('summary');
  details.append(summary);
  body.append(details);
  globalThis.__detailsToggleEvents = [];
  details.addEventListener('toggle', event => {
    __detailsToggleEvents.push(
      `${event.oldState}:${event.newState}:${event.source === null}`
    );
  });
  summary.click();
  return `${details.open}:${__detailsToggleEvents.length}`;
})()
"#,
        )
        .expect("summary activation setup should evaluate");
    assert_eq!(result, "true:0");

    assert!(!vm.has_ready_timeout());
    assert!(
        vm.run_one_dom_manipulation_task_executor_turn(
            PageDomManipulationTestFamily::ElementToggle,
            &loader,
        )
        .await
        .expect("details toggle event task should advance")
    );

    let result = vm
        .eval("globalThis.__detailsToggleEvents.join('|')")
        .expect("details toggle event result should evaluate");
    assert_eq!(result, "closed:open:true");
}

#[cfg(feature = "devtools")]
#[test]
fn pointer_click_enters_shadow_root_for_label_activation() {
    const LABEL_HIT_X: f64 = 10.0;
    // Chromium's checkbox UA margin places the following label at y=31 for
    // this fixture. Hit inside the label rather than the intervening margin.
    const LABEL_HIT_Y: f64 = 35.0;

    let mut vm = new_rendered_test_vm(
        "https://shadow-label-click.test/path/index.html",
        r#"<html><body><div id="host" class="h-screen"></div></body></html>"#,
    );
    vm.eval(
        r#"
const root = document.getElementById('host').attachShadow({ mode: 'open' });
const input = document.createElement('input');
input.id = 'target';
input.type = 'checkbox';
input.style.cssText = 'display:block;width:20px;height:20px';
root.appendChild(input);
const label = document.createElement('label');
label.htmlFor = 'target';
label.textContent = 'Shadow label';
label.style.cssText = 'display:block;width:120px;height:30px';
root.appendChild(label);
"#,
    )
    .expect("shadow label setup should evaluate");

    vm.publish_layout_for_test()
        .expect("publish geometry before coordinate input");

    vm.dispatch_mouse_event_at_point(LABEL_HIT_X, LABEL_HIT_Y, "mousedown", 0, None, 0.0, 0.0)
        .expect("shadow label mousedown should dispatch");
    let outcome = vm
        .dispatch_mouse_event_at_point(LABEL_HIT_X, LABEL_HIT_Y, "mouseup", 0, None, 0.0, 0.0)
        .expect("shadow label mouseup should dispatch");

    assert!(outcome.handled);
    let checked = vm
        .eval("document.getElementById('host').shadowRoot.getElementById('target').checked")
        .expect("shadow checkbox state should evaluate");
    assert_eq!(checked, "true");
}

#[test]
fn submit_button_click_queues_pending_top_level_location_navigation() {
    let mut vm = new_storage_test_vm("https://form-submit-navigation.test/path/index.html");

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const form = document.createElement('form');
  form.action = '/submit?from=form';
  const input = document.createElement('input');
  input.type = 'hidden';
  input.name = 'from';
  input.value = 'form';
  const button = document.createElement('button');
  button.type = 'submit';
  form.appendChild(input);
  form.appendChild(button);
  document.body.appendChild(form);
  button.click();
})()
"#,
    )
    .expect("submit button click should execute");

    let pending = vm
        .take_pending_location_navigation_with_seed()
        .expect("submit button click should queue a pending location navigation");
    assert_eq!(
        pending.url.as_str(),
        "https://form-submit-navigation.test/submit?from=form"
    );
    assert!(
        pending.entry_seed.is_none(),
        "default form submission should not synthesize a history seed"
    );
}

#[cfg(feature = "devtools")]
#[test]
fn enter_implicitly_submits_single_search_input_without_a_submit_button() {
    let mut vm = new_parsed_test_vm(
        "https://implicit-search-submit.test/",
        r#"<html><body>
            <form action="/search">
              <button type="button">toggle</button>
              <input id="query" name="q" type="search" value="Nvidia RTX 4090">
            </form>
        </body></html>"#,
    );
    vm.eval(
        r#"
window.__submitterWasNull = false;
document.querySelector('form').addEventListener('submit', event => {
  window.__submitterWasNull = event.submitter === null;
});
document.getElementById('query').focus();
"#,
    )
    .expect("implicit submission fixture should initialize");

    let outcome = vm
        .dispatch_key_event("keydown", "Enter", "Enter", "\r", 0, false, true)
        .expect("Enter keydown should dispatch");

    assert!(outcome.handled);
    assert!(outcome.triggered_top_level_navigation);
    assert_eq!(
        vm.eval("String(window.__submitterWasNull)")
            .expect("submitter state should evaluate"),
        "true"
    );
    let pending = vm
        .take_pending_location_navigation_with_seed()
        .expect("implicit submission should queue a location navigation");
    assert_eq!(
        pending.url.as_str(),
        "https://implicit-search-submit.test/search?q=Nvidia+RTX+4090"
    );
}

#[cfg(feature = "devtools")]
#[test]
fn enter_implicitly_clicks_the_default_submit_button() {
    let mut vm = new_parsed_test_vm(
        "https://implicit-default-button.test/",
        r#"<html><body>
            <form action="/search">
              <input id="query" name="q" type="search" value="moli">
              <button id="submitter" type="submit" name="source" value="header">Search</button>
            </form>
        </body></html>"#,
    );
    vm.eval(
        r#"
window.__events = [];
const submitter = document.getElementById('submitter');
submitter.addEventListener('click', event => {
  __events.push(`click:${event.detail}`);
});
document.querySelector('form').addEventListener('submit', event => {
  __events.push(`submit:${event.submitter === submitter}`);
});
document.getElementById('query').focus();
"#,
    )
    .expect("default submit button fixture should initialize");

    let outcome = vm
        .dispatch_key_event("keydown", "Enter", "Enter", "\r", 0, false, true)
        .expect("Enter keydown should dispatch");

    assert!(outcome.handled);
    assert!(outcome.triggered_top_level_navigation);
    assert_eq!(
        vm.eval("`${__events.join('|')}|focus:${document.activeElement.id}`")
            .expect("implicit activation events should evaluate"),
        "click:0|submit:true|focus:query"
    );
    let pending = vm
        .take_pending_location_navigation_with_seed()
        .expect("default submit button should queue a location navigation");
    assert_eq!(
        pending.url.as_str(),
        "https://implicit-default-button.test/search?q=moli&source=header"
    );
}

#[cfg(feature = "devtools")]
#[test]
fn enter_does_not_implicitly_submit_multiple_blocking_inputs_without_a_submit_button() {
    let mut vm = new_parsed_test_vm(
        "https://implicit-multiple-inputs.test/",
        r#"<html><body>
            <form action="/search">
              <input id="query" name="q" type="search" value="moli">
              <input name="scope" type="text" value="all">
            </form>
        </body></html>"#,
    );
    vm.eval(
        r#"
window.__submitCount = 0;
document.querySelector('form').addEventListener('submit', () => __submitCount++);
document.getElementById('query').focus();
"#,
    )
    .expect("multiple blocker fixture should initialize");

    let outcome = vm
        .dispatch_key_event("keydown", "Enter", "Enter", "\r", 0, false, true)
        .expect("Enter keydown should dispatch");

    assert!(outcome.handled);
    assert!(!outcome.triggered_top_level_navigation);
    assert_eq!(
        vm.eval("String(window.__submitCount)")
            .expect("submit count should evaluate"),
        "0"
    );
    assert!(vm.take_pending_location_navigation_with_seed().is_none());
}

#[cfg(feature = "devtools")]
#[test]
fn canceling_an_implicit_submit_event_prevents_navigation() {
    let mut vm = new_parsed_test_vm(
        "https://implicit-canceled-submit.test/",
        r#"<html><body>
            <form action="/search">
              <input id="query" name="q" type="search" value="moli">
            </form>
        </body></html>"#,
    );
    vm.eval(
        r#"
window.__submitCount = 0;
document.querySelector('form').addEventListener('submit', event => {
  __submitCount++;
  event.preventDefault();
});
document.getElementById('query').focus();
"#,
    )
    .expect("canceled implicit submission fixture should initialize");

    let outcome = vm
        .dispatch_key_event("keydown", "Enter", "Enter", "\r", 0, false, true)
        .expect("Enter keydown should dispatch");

    assert!(outcome.handled);
    assert!(!outcome.triggered_top_level_navigation);
    assert_eq!(
        vm.eval("String(window.__submitCount)")
            .expect("submit count should evaluate"),
        "1"
    );
    assert!(vm.take_pending_location_navigation_with_seed().is_none());
}

#[cfg(feature = "devtools")]
#[test]
fn disabled_default_submit_button_suppresses_implicit_submission() {
    let mut vm = new_parsed_test_vm(
        "https://implicit-disabled-default.test/",
        r#"<html><body><form action="/search">
            <input id="query" name="q" type="search" value="moli">
            <button id="disabled" type="submit" disabled>Disabled</button>
            <button id="second" type="submit">Second</button>
        </form></body></html>"#,
    );
    vm.eval(
        r#"
window.__events = [];
for (const id of ['disabled', 'second']) {
  document.getElementById(id).addEventListener('click', () => __events.push(`click:${id}`));
}
document.querySelector('form').addEventListener('submit', () => __events.push('submit'));
document.getElementById('query').focus();
"#,
    )
    .expect("disabled default button fixture should initialize");

    vm.dispatch_key_event("keydown", "Enter", "Enter", "\r", 0, false, true)
        .expect("Enter keydown should dispatch");

    assert_eq!(
        vm.eval("`${__events.join('|')}|focus:${document.activeElement.id}`")
            .expect("disabled default state should evaluate"),
        "|focus:query"
    );
    assert!(vm.take_pending_location_navigation_with_seed().is_none());
}

#[cfg(feature = "devtools")]
#[test]
fn external_form_owned_submit_button_participates_in_document_tree_order() {
    let mut vm = new_parsed_test_vm(
        "https://implicit-external-default.test/",
        r#"<html><body>
            <button id="external" type="submit" form="search">External</button>
            <form id="search">
              <input id="query" name="q" type="search" value="moli">
              <button id="inside" type="submit">Inside</button>
            </form>
        </body></html>"#,
    );
    vm.eval(
        r#"
window.__events = [];
for (const id of ['external', 'inside']) {
  document.getElementById(id).addEventListener('click', event => {
    __events.push(`click:${id}:${event.detail}:${event.isTrusted}`);
  });
}
document.getElementById('search').addEventListener('submit', event => {
  __events.push(`submit:${event.submitter.id}`);
  event.preventDefault();
});
document.getElementById('query').focus();
"#,
    )
    .expect("external default button fixture should initialize");

    vm.dispatch_key_event("keydown", "Enter", "Enter", "\r", 0, false, true)
        .expect("Enter keydown should dispatch");

    assert_eq!(
        vm.eval("`${__events.join('|')}|focus:${document.activeElement.id}`")
            .expect("external default state should evaluate"),
        "click:external:0:true|submit:external|focus:query"
    );
    assert!(vm.take_pending_location_navigation_with_seed().is_none());
}

#[cfg(feature = "devtools")]
#[test]
fn image_input_is_the_default_submit_button_and_serializes_click_coordinates() {
    let mut vm = new_parsed_test_vm(
        "https://implicit-image-default.test/",
        r#"<html><body><form action="/search">
            <input id="query" name="q" type="search" value="moli">
            <input id="image" name="photo" type="image" style="width:20px;height:20px">
            <button id="second" name="wrong" value="yes" type="submit">Second</button>
        </form></body></html>"#,
    );
    vm.eval(
        r#"
window.__events = [];
document.getElementById('image').addEventListener('click', event => {
  __events.push(`click:image:${event.detail}:${event.isTrusted}`);
});
document.querySelector('form').addEventListener('submit', event => {
  __events.push(`submit:${event.submitter.id}`);
});
document.getElementById('query').focus();
"#,
    )
    .expect("image default button fixture should initialize");

    let outcome = vm
        .dispatch_key_event("keydown", "Enter", "Enter", "\r", 0, false, true)
        .expect("Enter keydown should dispatch");

    assert!(outcome.triggered_top_level_navigation);
    assert_eq!(
        vm.eval("`${__events.join('|')}|focus:${document.activeElement.id}`")
            .expect("image default state should evaluate"),
        "click:image:0:true|submit:image|focus:query"
    );
    let pending = vm
        .take_pending_location_navigation_with_seed()
        .expect("image default button should queue a location navigation");
    assert_eq!(
        pending.url.as_str(),
        "https://implicit-image-default.test/search?q=moli&photo.x=0&photo.y=0"
    );
}

#[cfg(feature = "devtools")]
#[test]
fn raw_keydown_waits_for_the_character_phase_before_implicit_submission() {
    let mut vm = new_parsed_test_vm(
        "https://implicit-character-phase.test/",
        r#"<html><body><form><input id="query" type="search"></form></body></html>"#,
    );
    vm.eval(
        r#"
window.__events = [];
document.querySelector('form').addEventListener('submit', event => {
  __events.push('submit');
  event.preventDefault();
});
document.getElementById('query').focus();
"#,
    )
    .expect("character phase fixture should initialize");

    vm.dispatch_key_event("keydown", "Enter", "Enter", "", 0, false, false)
        .expect("raw Enter keydown should dispatch");
    assert_eq!(
        vm.eval("__events.join('|')")
            .expect("raw keydown event state should evaluate"),
        ""
    );

    vm.dispatch_key_event("keypress", "Enter", "Enter", "\r", 0, false, true)
        .expect("Enter character phase should dispatch");
    assert_eq!(
        vm.eval("__events.join('|')")
            .expect("character phase event state should evaluate"),
        "submit"
    );
    assert!(vm.take_pending_location_navigation_with_seed().is_none());
}

#[cfg(feature = "devtools")]
#[test]
fn canceling_keydown_or_keypress_prevents_implicit_submission() {
    for canceled_event in ["keydown", "keypress"] {
        let mut vm = new_parsed_test_vm(
            "https://implicit-canceled-key-event.test/",
            r#"<html><body><form><input id="query" type="search"></form></body></html>"#,
        );
        vm.eval(&format!(
            r#"
window.__submitCount = 0;
const query = document.getElementById('query');
query.addEventListener('{canceled_event}', event => event.preventDefault());
document.querySelector('form').addEventListener('submit', () => __submitCount++);
query.focus();
"#
        ))
        .expect("canceled key event fixture should initialize");

        vm.dispatch_key_event("keydown", "Enter", "Enter", "\r", 0, false, true)
            .expect("Enter keydown should dispatch");

        assert_eq!(
            vm.eval("String(window.__submitCount)")
                .expect("submit count should evaluate"),
            "0",
            "canceling {canceled_event} must suppress implicit submission"
        );
        assert!(vm.take_pending_location_navigation_with_seed().is_none());
    }
}

#[cfg(feature = "devtools")]
#[test]
fn enter_beforeinput_precedes_implicit_submission_and_can_cancel_it() {
    for with_button in [false, true] {
        for (event_name, key, code) in [
            ("keydown", "Enter", "Enter"),
            ("keypress", "Enter", "Enter"),
            ("keypress", "", ""),
        ] {
            for cancel_beforeinput in [false, true] {
                let mut vm = new_parsed_test_vm(
                    "https://implicit-beforeinput.test/",
                    r#"<html><body><form>
                        <input id="query" name="q" value="moli">
                        <button id="submitter" type="submit">Search</button>
                    </form></body></html>"#,
                );
                vm.eval(&format!(
                    r#"
window.__events = [];
window.__beforeInput = null;
const query = document.getElementById('query');
const submitter = document.getElementById('submitter');
if (!{with_button}) submitter.remove();
for (const type of ['keydown', 'keypress', 'keyup', 'input']) {{
  query.addEventListener(type, () => __events.push(type));
}}
query.addEventListener('beforeinput', event => {{
  __events.push('beforeinput');
  __beforeInput = [event instanceof InputEvent, event.target === query,
    event.inputType, event.data, event.bubbles, event.cancelable,
    event.composed, event.isTrusted];
  if ({cancel_beforeinput}) event.preventDefault();
}});
submitter.addEventListener('click', () => __events.push('click'));
document.querySelector('form').addEventListener('submit', event => {{
  __events.push('submit');
  event.preventDefault();
}});
query.focus();
"#
                ))
                .expect("implicit beforeinput fixture should initialize");

                let outcome = vm
                    .dispatch_key_event(event_name, key, code, "\r", 0, false, true)
                    .expect("Enter character phase should dispatch");
                vm.dispatch_key_event("keyup", "Enter", "Enter", "", 0, false, false)
                    .expect("Enter keyup should dispatch");

                let mut expected = Vec::new();
                if event_name == "keydown" {
                    expected.push("keydown");
                }
                expected.extend(["keypress", "beforeinput"]);
                if !cancel_beforeinput {
                    if with_button {
                        expected.push("click");
                    }
                    expected.push("submit");
                }
                expected.push("keyup");
                assert_eq!(
                    vm.eval("__events.join('|')")
                        .expect("implicit beforeinput event order should evaluate"),
                    expected.join("|"),
                    "with_button={with_button}, event_name={event_name}, key={key:?}, cancel_beforeinput={cancel_beforeinput}"
                );
                assert_eq!(
                    vm.eval("JSON.stringify(__beforeInput)")
                        .expect("Enter beforeinput properties should evaluate"),
                    r#"[true,true,"insertLineBreak",null,true,true,true,true]"#
                );
                assert_eq!(
                    vm.eval("query.value")
                        .expect("input value should remain unchanged"),
                    "moli"
                );
                assert!(!outcome.triggered_top_level_navigation);
                assert!(vm.take_pending_location_navigation_with_seed().is_none());
            }
        }
    }
}

#[cfg(feature = "devtools")]
#[test]
fn canceled_raw_keydown_suppresses_only_its_following_implicit_submit_char_phase() {
    let mut vm = new_parsed_test_vm(
        "https://implicit-canceled-raw-keydown.test/",
        r#"<html><body><form><input id="query" type="search"></form></body></html>"#,
    );
    vm.eval(
        r#"
window.__cancelKeydown = true;
window.__submitCount = 0;
const query = document.getElementById('query');
query.addEventListener('keydown', event => {
  if (__cancelKeydown) event.preventDefault();
});
document.querySelector('form').addEventListener('submit', event => {
  __submitCount++;
  event.preventDefault();
});
query.focus();
"#,
    )
    .expect("canceled raw keydown fixture should initialize");

    vm.dispatch_key_event("keydown", "Enter", "Enter", "", 0, false, false)
        .expect("canceled raw Enter keydown should dispatch");
    vm.dispatch_key_event("keypress", "", "", "\r", 0, false, true)
        .expect("suppressed Enter character phase should settle");
    assert_eq!(
        vm.eval("String(window.__submitCount)")
            .expect("suppressed submit count should evaluate"),
        "0"
    );

    vm.eval("window.__cancelKeydown = false")
        .expect("keydown cancellation should disable");
    vm.dispatch_key_event("keydown", "Enter", "Enter", "", 0, false, false)
        .expect("allowed raw Enter keydown should dispatch");
    vm.dispatch_key_event("keypress", "", "", "\r", 0, false, true)
        .expect("allowed Enter character phase should dispatch");
    assert_eq!(
        vm.eval("String(window.__submitCount)")
            .expect("allowed submit count should evaluate"),
        "1"
    );
    assert!(vm.take_pending_location_navigation_with_seed().is_none());
}

#[cfg(feature = "devtools")]
#[test]
fn implicit_submission_runs_constraint_validation() {
    let mut vm = new_parsed_test_vm(
        "https://implicit-constraint-validation.test/",
        r#"<html><body><form action="/search">
            <input id="query" name="q" type="search" required>
            <button id="submitter" type="submit">Search</button>
        </form></body></html>"#,
    );
    vm.eval(
        r#"
window.__events = [];
document.getElementById('submitter').addEventListener('click', () => __events.push('click'));
document.getElementById('query').addEventListener('invalid', () => __events.push('invalid'));
document.querySelector('form').addEventListener('submit', () => __events.push('submit'));
document.getElementById('query').focus();
"#,
    )
    .expect("constraint validation fixture should initialize");

    vm.dispatch_key_event("keydown", "Enter", "Enter", "\r", 0, false, true)
        .expect("Enter keydown should dispatch");

    assert_eq!(
        vm.eval("__events.join('|')")
            .expect("constraint validation events should evaluate"),
        "click|invalid"
    );
    assert!(vm.take_pending_location_navigation_with_seed().is_none());
}

#[cfg(feature = "devtools")]
#[test]
fn textarea_enter_inserts_one_newline_during_the_character_phase_without_submitting() {
    let mut vm = new_parsed_test_vm(
        "https://textarea-enter-character-phase.test/",
        r#"<html><body><form><textarea id="editor">x</textarea></form></body></html>"#,
    );
    vm.eval(
        r#"
window.__submitCount = 0;
document.querySelector('form').addEventListener('submit', () => __submitCount++);
const editor = document.getElementById('editor');
editor.focus();
editor.setSelectionRange(1, 1);
"#,
    )
    .expect("textarea Enter fixture should initialize");

    vm.dispatch_key_event("keydown", "Enter", "Enter", "", 0, false, false)
        .expect("raw Enter keydown should dispatch");
    assert_eq!(
        vm.eval("document.getElementById('editor').value")
            .expect("textarea value after raw keydown should evaluate"),
        "x"
    );

    vm.dispatch_key_event("keypress", "Enter", "Enter", "\r", 0, false, true)
        .expect("Enter character phase should dispatch");
    assert_eq!(
        vm.eval("`${document.getElementById('editor').value}|${__submitCount}`")
            .expect("textarea character phase state should evaluate"),
        "x\n|0"
    );
    assert!(vm.take_pending_location_navigation_with_seed().is_none());
}

#[cfg(feature = "devtools")]
#[test]
fn carriage_return_in_character_text_preserves_text_without_implicit_submission() {
    for (control, expected_value) in [
        (r#"<input id="editor">"#, "a b"),
        (r#"<textarea id="editor"></textarea>"#, "a\nb"),
    ] {
        for (event_name, key, code) in [
            ("keydown", "a", "KeyA"),
            ("keydown", "", ""),
            ("keypress", "a", ""),
            ("keypress", "", ""),
        ] {
            for text in ["a\rb", "a\r\nb"] {
                let mut vm = new_parsed_test_vm(
                    "https://carriage-return-character-text.test/",
                    &format!(
                        r#"<html><body><form>{control}
                            <button id="submitter" type="submit">Submit</button>
                        </form></body></html>"#
                    ),
                );
                vm.eval(
                    r#"
window.__events = [];
const editor = document.getElementById('editor');
for (const type of ['beforeinput', 'input']) {
  editor.addEventListener(type, () => __events.push(type));
}
document.getElementById('submitter').addEventListener('click', () => __events.push('click'));
document.querySelector('form').addEventListener('submit', event => {
  __events.push('submit');
  event.preventDefault();
});
editor.focus();
"#,
                )
                .expect("carriage return text fixture should initialize");

                let outcome = vm
                    .dispatch_key_event(event_name, key, code, text, 0, false, true)
                    .expect("character text should dispatch");

                assert_eq!(
                    vm.eval("editor.value")
                        .expect("control value should evaluate"),
                    expected_value,
                    "control={control}, event_name={event_name}, key={key:?}, text={text:?}"
                );
                assert_eq!(
                    vm.eval("__events.join('|')")
                        .expect("text insertion events should evaluate"),
                    "beforeinput|input"
                );
                assert!(!outcome.triggered_top_level_navigation);
                assert!(vm.take_pending_location_navigation_with_seed().is_none());
            }
        }
    }
}

#[cfg(feature = "devtools")]
#[test]
fn standalone_carriage_return_character_preserves_enter_default_actions() {
    for (control, expected_value, expected_submit_count) in [
        (r#"<input id="editor">"#, "", 1),
        (r#"<textarea id="editor"></textarea>"#, "\n", 0),
    ] {
        let mut vm = new_parsed_test_vm(
            "https://standalone-carriage-return.test/",
            &format!(r#"<html><body><form>{control}</form></body></html>"#),
        );
        vm.eval(
            r#"
window.__submitCount = 0;
document.querySelector('form').addEventListener('submit', event => {
  __submitCount++;
  event.preventDefault();
});
document.getElementById('editor').focus();
"#,
        )
        .expect("standalone carriage return fixture should initialize");

        let outcome = vm
            .dispatch_key_event("keypress", "", "", "\r", 0, false, true)
            .expect("keyless Enter character phase should dispatch");

        assert_eq!(
            vm.eval("document.getElementById('editor').value")
                .expect("control value should evaluate"),
            expected_value,
            "control={control}"
        );
        assert_eq!(
            vm.eval("String(__submitCount)")
                .expect("submit count should evaluate"),
            expected_submit_count.to_string(),
            "control={control}"
        );
        assert!(!outcome.triggered_top_level_navigation);
        assert!(vm.take_pending_location_navigation_with_seed().is_none());
    }
}

#[test]
fn empty_get_form_submit_replaces_existing_action_query() {
    let mut vm = new_storage_test_vm("https://form-empty-get.test/path/index.html");

    vm.eval(
        r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const form = document.createElement('form');
  form.action = '/submit?debug=true';
  form.method = 'get';
  document.body.appendChild(form);
  form.submit();
})()
"#,
    )
    .expect("empty GET form submit should execute");

    let pending = vm
        .take_pending_location_navigation_with_seed()
        .expect("empty GET form submit should queue a pending location navigation");
    assert_eq!(pending.url.as_str(), "https://form-empty-get.test/submit?");
}

#[test]
fn textarea_hard_wrap_is_ascii_case_insensitive_in_form_entries() {
    let mut vm = new_storage_test_vm("https://textarea-hard-wrap.test/path/index.html");

    let form_data_values = vm
        .eval(
            r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || root.appendChild(document.createElement('body'));
  const form = document.createElement('form');
  form.action = '/submit';
  const add = (name, wrap, cols, value) => {
    const textarea = document.createElement('textarea');
    textarea.name = name;
    textarea.setAttribute('wrap', wrap);
    textarea.setAttribute('cols', cols);
    textarea.value = value;
    form.append(textarea);
    return textarea;
  };
  const lower = add('lower', 'hard', '7', 'hello world');
  add('mixed', 'HaRd', '7', 'hello world');
  add('soft', 'SoFt', '7', 'hello world');
  add('invalid', 'ſoft', '7', 'hello world');
  add('existing', 'HARD', '3', 'ab\ncdef');
  body.append(form);
  const data = new FormData(form);
  const visible = value => value.replaceAll('\n', '<LF>');
  const result = [
    lower.value.includes('\n'),
    ...['lower', 'mixed', 'soft', 'invalid', 'existing'].map(name => visible(data.get(name)))
  ].join('|');
  form.submit();
  return result;
})()
"#,
        )
        .expect("textarea hard-wrap form submission should evaluate");

    assert_eq!(
        form_data_values,
        "false|hello w<LF>orld|hello w<LF>orld|hello world|hello world|ab<LF>cde<LF>f"
    );

    let pending = vm
        .take_pending_location_navigation_with_seed()
        .expect("textarea GET submission should queue a pending navigation");
    let values = pending
        .url
        .query_pairs()
        .into_owned()
        .collect::<std::collections::HashMap<_, _>>();
    assert_eq!(
        values.get("lower").map(String::as_str),
        Some("hello w\r\norld")
    );
    assert_eq!(
        values.get("mixed").map(String::as_str),
        Some("hello w\r\norld")
    );
    assert_eq!(values.get("soft").map(String::as_str), Some("hello world"));
    assert_eq!(
        values.get("invalid").map(String::as_str),
        Some("hello world")
    );
    assert_eq!(
        values.get("existing").map(String::as_str),
        Some("ab\r\ncde\r\nf")
    );
}

#[test]
fn get_form_submit_dispatches_cancelable_navigate_event_with_source_element() {
    let mut vm = new_storage_test_vm("https://form-get-navigate.test/path/index.html");

    let result = vm
        .eval(
            r#"
(() => {
  if (!document.documentElement) {
    document.appendChild(document.createElement('html'));
  }
  if (!document.body) {
    document.documentElement.appendChild(document.createElement('body'));
  }
  const form = document.createElement('form');
  form.action = '';
  document.body.appendChild(form);
  let seen = [];
  navigation.onnavigate = event => {
    seen.push([
      event.navigationType,
      event.cancelable,
      event.canIntercept,
      event.hashChange,
      event.formData === null,
      event.sourceElement === form,
      event.destination.url
    ].join('|'));
    event.preventDefault();
  };
  form.submit();
  return seen.join(',');
})()
"#,
        )
        .expect("GET form submit navigate event probe should evaluate");

    assert_eq!(
        result,
        "replace|true|true|false|true|true|https://form-get-navigate.test/path/index.html?"
    );
    assert!(
        vm.take_pending_location_navigation_with_seed().is_none(),
        "prevented GET form navigate event should not queue a location navigation"
    );
}
#[test]
fn form_top_and_parent_targets_queue_plain_top_level_navigation() {
    for target in ["_top", "_parent", "_ToP", "_PaReNt", "_SeLf"] {
        let mut vm = new_storage_test_vm("https://form-target-navigation.test/path/index.html");

        vm.eval(&format!(
            r#"
(() => {{
  if (!document.documentElement) {{
    document.appendChild(document.createElement('html'));
  }}
  if (!document.body) {{
    document.documentElement.appendChild(document.createElement('body'));
  }}
  const form = document.createElement('form');
  form.action = '/submit';
  form.target = '{target}';
  const input = document.createElement('input');
  input.type = 'hidden';
  input.name = 'target';
  input.value = '{target}';
  const button = document.createElement('button');
  button.type = 'submit';
  form.appendChild(input);
  form.appendChild(button);
  document.body.appendChild(form);
  button.click();
}})()
"#
        ))
        .expect("submit button click should execute");

        let pending = vm
            .take_pending_location_navigation_with_seed()
            .expect("targeted form submit should queue a pending location navigation");
        assert_eq!(
            pending.url.as_str(),
            format!("https://form-target-navigation.test/submit?target={target}")
        );
        assert!(
            pending.entry_seed.is_none(),
            "{target} form submission should not synthesize a history seed"
        );
    }
}

#[test]
fn native_form_keywords_resolve_from_owner_for_get_and_post() {
    for depth in 0usize..=2 {
        for target in ["_self", "_PARENT", "_top"] {
            for method in ["get", "post"] {
                for api in ["submit", "requestSubmit"] {
                    let mut vm = new_parsed_test_vm(
                        "https://form-target.test/source",
                        "<!doctype html><body></body>",
                    );
                    vm.eval(&format!(r#"
                        (() => {{
                            let source=document;
                            for(let i=0;i<{depth};i++) {{
                                const frame=source.createElement('iframe');
                                (source.body||source.documentElement||source).appendChild(frame);
                                frame.srcdoc='<body></body>';
                                source=frame.contentDocument;
                            }}
                            const form=source.createElement('form');
                            form.method={method:?};form.target={target:?};
                            form.action='https://form-target.test/submitted';
                            const input=source.createElement('input');input.name='value';input.value='b';
                            form.appendChild(input);source.body.appendChild(form);
                            HTMLFormElement.prototype[{api:?}].call(form);
                        }})()
                    "#)).expect("cross-realm native form submission");
                    let expected_depth = match target {
                        "_top" => 0,
                        "_PARENT" => depth.saturating_sub(1),
                        _ => depth,
                    };
                    let expected_url = if method == "get" {
                        "https://form-target.test/submitted?value=b"
                    } else {
                        "https://form-target.test/submitted"
                    };
                    let description =
                        format!("depth={depth} target={target} method={method} api={api}");
                    let root_pending = vm.take_pending_location_navigation_with_seed();
                    if expected_depth == 0 {
                        let pending = root_pending.expect(&description);
                        assert_eq!(pending.url.as_str(), expected_url, "{description}");
                        assert_eq!(
                            pending.request_method,
                            method.to_ascii_uppercase(),
                            "{description}"
                        );
                        assert_eq!(
                            pending.request_body.as_deref(),
                            (method == "post").then_some(&b"value=b"[..]),
                            "{description}"
                        );
                    } else {
                        assert!(
                            root_pending.is_none(),
                            "{description}: must retain top document"
                        );
                    }
                    let mut parent_handle = None;
                    for index in 0..depth {
                        let host = vm._context_host.borrow();
                        let handle = parent_handle
                            .map_or_else(
                                || host.child_browsing_context_handle_by_index(0),
                                |parent| {
                                    host.child_browsing_context_child_frame_handle_by_index(
                                        parent, 0,
                                    )
                                },
                            )
                            .expect(&description);
                        parent_handle = Some(handle);
                        let pending =
                            host.child_browsing_context_pending_live_navigation_for_test(handle);
                        if expected_depth != index + 1 {
                            assert!(
                                pending.is_none(),
                                "{description}: unexpected frame {index} navigation: {pending:?}"
                            );
                            continue;
                        }
                        use crate::native_bridge::ChildBrowsingContextBootstrap;
                        match pending.expect(&description) {
                            ChildBrowsingContextBootstrap::Url(url) if method == "get" => {
                                assert_eq!(url.as_str(), expected_url, "{description}")
                            }
                            ChildBrowsingContextBootstrap::Request(request) => {
                                assert_eq!(request.url.as_str(), expected_url, "{description}");
                                assert_eq!(
                                    request.method,
                                    method.to_ascii_uppercase(),
                                    "{description}"
                                );
                                assert_eq!(
                                    request.body.as_deref(),
                                    (method == "post").then_some(&b"value=b"[..]),
                                    "{description}"
                                );
                                if method == "post" {
                                    assert_eq!(
                                        request.request_headers,
                                        vec![(
                                            "Content-Type".into(),
                                            "application/x-www-form-urlencoded".into()
                                        )],
                                        "{description}"
                                    );
                                }
                            }
                            other => panic!("{description}: unexpected request {other:?}"),
                        }
                    }
                }
            }
        }
    }
}
