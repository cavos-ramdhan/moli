use super::*;

#[test]
fn legacy_node_arguments_use_native_brands_and_callee_realms() {
    let mut vm = new_parsed_test_vm(
        "https://node-arguments.test/",
        "<!doctype html><body><iframe id=child></iframe></body>",
    );
    vm.eval(include_str!("node_arguments.js")).unwrap();
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__nodeArgumentResults.failures)")
            .unwrap(),
        "[]"
    );
}

#[test]
fn legacy_node_relations_share_native_trees_across_documents() {
    let mut vm = new_parsed_test_vm(
        "https://node-relations.test/",
        "<!doctype html><body><iframe id=child></iframe></body>",
    );
    vm.eval(include_str!("node_relations.js")).unwrap();
    assert_eq!(
        vm.eval("JSON.stringify(globalThis.__nodeArgumentResults.failures)")
            .unwrap(),
        "[]"
    );
}

#[test]
fn dom_receiver_templates_preserve_cross_realm_native_identity() {
    let mut vm = new_storage_test_vm("https://dom-receiver-realms.test/");
    vm.eval(
        r#"
const root = document.appendChild(document.createElement('html'));
const body = root.appendChild(document.createElement('body'));
body.appendChild(document.createElement('iframe')).id = 'receiver-frame';
"#,
    )
    .unwrap();
    materialize_single_child_default_realm_for_test(&mut vm, "DOM receiver template child Realm");
    let result = vm.eval(r#"
(() => {
  const child = document.getElementById('receiver-frame').contentWindow;
  const failures = [];
  for (const [callee, owner] of [[window, child], [child, window]]) {
    const doc = owner.document.implementation.createHTMLDocument('original');
    const title = Object.getOwnPropertyDescriptor(callee.Document.prototype, 'title');
    const data = Object.getOwnPropertyDescriptor(callee.CharacterData.prototype, 'data');
    const length = Object.getOwnPropertyDescriptor(callee.CharacterData.prototype, 'length').get;
    const text = doc.createTextNode('a');
    const button = doc.createElement('button');
    const click = callee.HTMLElement.prototype.click;
    const hidden = Object.getOwnPropertyDescriptor(callee.HTMLElement.prototype, 'hidden');
    Object.setPrototypeOf(text, null);
    Object.setPrototypeOf(button, null);
    Object.setPrototypeOf(doc, null);
    title.set.call(doc, 'changed');
    if (title.get.call(doc) !== 'changed') failures.push('Document native identity');
    data.set.call(text, 'a\uD800');
    callee.CharacterData.prototype.appendData.call(text, 'b');
    if (data.get.call(text) !== 'a\uD800b' || length.call(text) !== 3) failures.push('CharacterData native identity');
    hidden.set.call(button, true);
    if (hidden.get.call(button) !== true) failures.push('HTMLElement native identity');
    click.call(button);
    for (const invoke of [
      () => title.set.call({}, 'bad'),
      () => length.call({}),
      () => callee.CharacterData.prototype.appendData.call({}, 'bad'),
      () => click.call({})
    ]) {
      try { invoke(); failures.push('accepted invalid cross-realm receiver'); }
      catch (error) {
        if (!(error instanceof callee.TypeError) || error instanceof owner.TypeError) failures.push('wrong error realm');
      }
    }
  }
  return JSON.stringify(failures);
})()
"#).unwrap();
    assert_eq!(result, "[]");
}

#[test]
fn dom_receiver_templates_allow_registered_native_proxy_event_targets() {
    let mut vm = new_storage_test_vm("https://native-proxy-event-target.test/");
    vm.eval(
        r#"
globalThis.nativeReceiver = document.implementation.createHTMLDocument('').createElement('select');
"#,
    )
    .unwrap();
    vm.with_default_context_scope_and_checkpoint_for_test(|scope, _host_ptr| {
        let global = scope.get_current_context().global(scope);
        let key = v8::String::new(scope, "nativeReceiver").unwrap();
        let value = global.get(scope, key.into()).unwrap();
        assert!(
            value.is_proxy(),
            "fixture must exercise a registered native Proxy"
        );
        let object = v8::Local::<v8::Object>::try_from(value).unwrap();
        assert!(crate::web_api_interfaces::EventTarget::is_instance(
            scope, object
        ));
        Ok(())
    })
    .unwrap();
    let result = vm.eval(r#"
(() => {
  const receiver = nativeReceiver;
  const failures = [];
  const {addEventListener: add, removeEventListener: remove, dispatchEvent: dispatch} = EventTarget.prototype;
  let calls = 0;
  const listener = () => calls++;
  add.call(receiver, 'test', listener);
  if (dispatch.call(receiver, new Event('test')) !== true) failures.push('first dispatch');
  remove.call(receiver, 'test', listener);
  if (dispatch.call(receiver, new Event('test')) !== true) failures.push('second dispatch');
  if (calls !== 1) failures.push(`listener calls: ${calls}`);
  let conversions = 0;
  const type = {toString() { conversions++; return 'test'; }};
  for (const proxy of [new Proxy(receiver, {}), Object.create(receiver)]) {
    for (const invoke of [() => add.call(proxy, type, listener), () => remove.call(proxy, type, listener), () => dispatch.call(proxy, new Event('test'))]) {
      try { invoke(); failures.push('accepted author receiver'); }
      catch (error) { if (!(error instanceof TypeError)) failures.push(error.name); }
    }
  }
  if (conversions !== 0) failures.push('converted author receiver arguments');
  return JSON.stringify(failures);
})()
"#).unwrap();
    assert_eq!(result, "[]");
}
