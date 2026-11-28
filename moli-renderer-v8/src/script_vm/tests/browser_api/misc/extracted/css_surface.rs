use super::*;

#[test]
fn empty_main_and_section_use_ordinary_css_block_geometry() {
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
              for (let i = 0; i < 40; i++) {
                document.body.appendChild(document.createElement("nav"));
              }
              const main = document.createElement("main");
              const child = document.createElement("section");
              child.id = "message-list";
              main.appendChild(child);
              document.body.appendChild(main);
              yield; // Publish this scene before reading its geometry.
const mainRect = main.getBoundingClientRect();
              const childRect = child.getBoundingClientRect();
              return JSON.stringify({
                main: {
                  top: mainRect.top,
                  width: mainRect.width,
                  height: mainRect.height,
                  clientWidth: main.clientWidth,
                  clientHeight: main.clientHeight
                },
                child: {
                  top: childRect.top,
                  width: childRect.width,
                  height: childRect.height,
                  offsetTop: child.offsetTop
                }
              });
            })()
            "#,
    )
    .expect("main geometry probe should evaluate");

    assert_eq!(
        result,
        r#"{"main":{"top":8,"width":1904,"height":0,"clientWidth":1904,"clientHeight":0},"child":{"top":8,"width":1904,"height":0,"offsetTop":8}}"#
    );
}
#[test]
fn dom_quad_factories_and_default_to_json_use_the_function_realm() {
    let mut vm = new_storage_test_vm("https://domquad-function-realm.test/");

    vm.eval(
        r#"
(() => {
  const root = document.documentElement ||
    document.appendChild(document.createElement("html"));
  const body = document.body || root.appendChild(document.createElement("body"));
  const frame = document.createElement("iframe");
  frame.id = "domquad-function-realm";
  body.appendChild(frame);
})()
"#,
    )
    .expect("DOMQuad factory child frame should be created");
    materialize_single_child_default_realm_for_test(&mut vm, "DOMQuad factory child Realm");

    let result = vm
        .eval(
            r#"
(() => {
  const other = document.getElementById("domquad-function-realm").contentWindow;
  const quad = other.DOMQuad.fromRect({x: 1, y: 2, width: 3, height: 4});
  const source = new DOMQuad({x: 7, y: 8});
  const json = other.DOMQuad.prototype.toJSON.call(source);
  return [
    quad instanceof other.DOMQuad,
    quad instanceof DOMQuad,
    quad.p1 instanceof other.DOMPoint,
    quad.p1 instanceof DOMPoint,
    quad.getBounds() instanceof other.DOMRect,
    quad.getBounds() instanceof DOMRect,
    Object.getPrototypeOf(json) === other.Object.prototype,
    json.p1 === source.p1,
    json.p1 instanceof DOMPoint,
    json.p1 instanceof other.DOMPoint
  ].join("|");
})()
"#,
        )
        .expect("DOMQuad function realm probe should evaluate");

    assert_eq!(
        result,
        "true|false|true|false|true|false|true|true|true|false"
    );
}

#[test]
fn dom_quad_generated_receivers_keep_registered_proxy_identity_and_error_realms() {
    let mut vm = new_storage_test_vm("https://domquad-native-receivers.test/");
    vm.eval(
        r#"
      globalThis.quadTarget = DOMQuad.fromRect({x:1,y:2,width:3,height:4});
      const root = document.documentElement || document.appendChild(document.createElement('html'));
      const body = document.body || root.appendChild(document.createElement('body'));
      const frame = document.createElement('iframe');
      frame.id = 'native-quad-frame';
      body.appendChild(frame);
    "#,
    )
    .unwrap();
    materialize_single_child_default_realm_for_test(&mut vm, "native Quad child Realm");
    vm.eval("globalThis.quadRealm = document.getElementById('native-quad-frame').contentWindow;")
        .unwrap();
    let context_ptr = &vm.current_main_world().unwrap().context as *const _;
    vm.with_context_scope_by_ptr_and_checkpoint_for_test(context_ptr, |scope, _| {
        let global = scope.get_current_context().global(scope);
        let key = crate::util::v8str(scope, "quadTarget");
        let target =
            v8::Local::<v8::Object>::try_from(global.get(scope, key.into()).unwrap()).unwrap();
        let handler = crate::util::new_null_prototype_object(scope);
        let proxy = v8::Proxy::new(scope, target, handler).unwrap();
        moli_webapi_declare::register_web_api_proxy(scope, proxy).unwrap();
        let key = crate::util::v8str(scope, "nativeQuad");
        assert_eq!(
            global.create_data_property(scope, key.into(), proxy.into()),
            Some(true)
        );
        Ok(())
    })
    .unwrap();
    assert_eq!(
        vm.eval(
            r#"
      (() => {
        let checks = 0;
        for (const realm of [window, quadRealm]) {
          const prototype = realm.DOMQuad.prototype;
          const getters = ['p1','p2','p3','p4'].map(name =>
            Object.getOwnPropertyDescriptor(prototype,name).get);
          for (const getter of getters) {
            if (getter.call(nativeQuad) !== getter.call(quadTarget)) throw Error('point identity');
            checks++;
          }
          const bounds = prototype.getBounds.call(nativeQuad);
          if (Object.getPrototypeOf(bounds) !== realm.DOMRect.prototype ||
              bounds.x !== 1 || bounds.y !== 2 || bounds.width !== 3 || bounds.height !== 4) {
            throw Error('bounds or realm');
          }
          checks++;
          const json = prototype.toJSON.call(nativeQuad);
          if (Object.getPrototypeOf(json) !== realm.Object.prototype ||
              json.p1 !== quadTarget.p1 || json.p4 !== quadTarget.p4) throw Error('JSON identity');
          checks++;
          let traps = 0;
          const author = new Proxy(nativeQuad, {
            get() {traps++; throw 42;},
            getPrototypeOf() {traps++; throw 43;}
          });
          const revoked = Proxy.revocable(nativeQuad,{});
          revoked.revoke();
          const operations = [...getters, prototype.getBounds, prototype.toJSON];
          for (const receiver of [author, revoked.proxy, Object.create(quadTarget)]) {
            for (const operation of operations) {
              let caught;
              try {operation.call(receiver);} catch (error) {caught = error;}
              if (Object.getPrototypeOf(caught) !== realm.TypeError.prototype || traps) {
                throw Error('invalid receiver or error realm');
              }
              checks++;
            }
          }
        }
        return String(checks);
      })()
    "#
        )
        .unwrap(),
        "48"
    );
}
