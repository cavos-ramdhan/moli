use super::*;

#[tokio::test]
async fn generated_maplike_and_setlike_for_each_use_callback_relevant_realm() {
    let mut vm = new_storage_test_vm("https://generated-collection-callback-realm.test/");

    vm.eval(
        r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement("html"));
  const body = document.body || root.appendChild(document.createElement("body"));
  const frame = document.createElement("iframe");
  body.appendChild(frame);
  globalThis.__collectionCallbackFrame = frame;
})()
"#,
    )
    .expect("generated collection callback realm setup should evaluate");
    assert_initial_about_blank_child_completed_synchronously_for_test(
        &mut vm,
        "generated collection callback realm setup",
    )
    .await;
    let _ = materialize_single_child_default_realm_for_test(
        &mut vm,
        "generated collection callback realm setup",
    );

    let result = vm
        .eval(
            r#"
(() => {
  class CollectionRealmElement extends HTMLElement {
    constructor() {
      super();
      this.internals = this.attachInternals();
    }
  }
  customElements.define("collection-realm-element", CollectionRealmElement);
  const states = new CollectionRealmElement().internals.states;
  states.add("--state");

  const sheet = new CSSStyleSheet();
  sheet.insertRule(`@font-feature-values realm_family {
    @annotation { feature: 9; }
  }`, 0);
  const featureValues = sheet.cssRules[0].annotation;

  const child = __collectionCallbackFrame.contentWindow;
  child.__collectionCallbackOwners = { states, featureValues };
  child.__collectionCallbackSeen = [];
  child.__collectionCallbackRealmMarker = "child";
  const makeCallback = child.Function(
    "kind",
    `return function(value, key, owner) {
      globalThis.__collectionCallbackSeen.push([
        globalThis.__collectionCallbackRealmMarker,
        this.receiverMarker,
        kind,
        key,
        Array.isArray(value) ? value.join(",") : value,
        owner === globalThis.__collectionCallbackOwners[kind]
      ].join(":"));
    }`
  );
  const setCallback = makeCallback("states");
  const mapCallback = makeCallback("featureValues");
  states.forEach(setCallback, { receiverMarker: "parent-this" });
  featureValues.forEach(mapCallback, { receiverMarker: "parent-this" });

  return JSON.stringify({
    setCallbackRealm:
      Object.getPrototypeOf(setCallback) === child.Function.prototype,
    mapCallbackRealm:
      Object.getPrototypeOf(mapCallback) === child.Function.prototype,
    seen: child.__collectionCallbackSeen
  });
})()
"#,
        )
        .expect("cross-Realm generated collection callbacks should evaluate");

    assert_eq!(
        result,
        r#"{"setCallbackRealm":true,"mapCallbackRealm":true,"seen":["child:parent-this:states:--state:--state:true","child:parent-this:featureValues:feature:9:true"]}"#
    );
}

#[tokio::test]
async fn explicit_collection_for_each_uses_callback_relevant_realm() {
    let mut vm = new_storage_test_vm("https://explicit-collection-callback-realm.test/");

    vm.eval(
        r#"
(() => {
  const root = document.documentElement || document.appendChild(document.createElement("html"));
  const body = document.body || root.appendChild(document.createElement("body"));
  const frame = document.createElement("iframe");
  body.appendChild(frame);
  globalThis.__explicitCollectionCallbackFrame = frame;
})()
"#,
    )
    .expect("explicit collection callback realm setup should evaluate");
    assert_initial_about_blank_child_completed_synchronously_for_test(
        &mut vm,
        "explicit collection callback realm setup",
    )
    .await;
    let _ = materialize_single_child_default_realm_for_test(
        &mut vm,
        "explicit collection callback realm setup",
    );

    let result = vm
        .eval(
            r#"
(() => {
  const body = document.body || document.documentElement;
  const styleTarget = document.createElement("div");
  styleTarget.style.color = "red";
  body.appendChild(styleTarget);
  const styleMap = styleTarget.computedStyleMap();
  const fonts = document.fonts;
  fonts.clear();
  fonts.add(new FontFace("realm-font", "local(Arial)"));
  const eventCounts = performance.eventCounts;
  const text = document.createTextNode("x");
  body.appendChild(text);
  const range = new Range();
  range.setStart(text, 0);
  range.setEnd(text, 1);
  const highlight = new Highlight(range);
  CSS.highlights.clear();
  CSS.highlights.set("realm-highlight", highlight);
  const registry = CSS.highlights;

  const child = __explicitCollectionCallbackFrame.contentWindow;
  child.__explicitCollectionOwners = {
    styleMap,
    fonts,
    eventCounts,
    highlight,
    registry
  };
  child.__explicitCollectionSeen = {};
  child.__explicitCollectionRealmMarker = "child";
  const makeCallback = child.Function(
    "kind",
    `return function(value, key, owner) {
      if (!(kind in globalThis.__explicitCollectionSeen)) {
        globalThis.__explicitCollectionSeen[kind] = [
          globalThis.__explicitCollectionRealmMarker,
          this.receiverMarker,
          arguments.length,
          owner === globalThis.__explicitCollectionOwners[kind]
        ].join(":");
      }
    }`
  );
  const callbacks = {};
  for (const [kind, collection] of Object.entries(
    child.__explicitCollectionOwners
  )) {
    const callback = makeCallback(kind);
    callbacks[kind] =
      Object.getPrototypeOf(callback) === child.Function.prototype;
    collection.forEach(callback, { receiverMarker: "parent-this" });
  }

  return JSON.stringify({
    callbacks,
    seen: child.__explicitCollectionSeen
  });
})()
"#,
        )
        .expect("cross-Realm explicit collection callbacks should evaluate");

    assert_eq!(
        result,
        r#"{"callbacks":{"styleMap":true,"fonts":true,"eventCounts":true,"highlight":true,"registry":true},"seen":{"styleMap":"child:parent-this:3:true","fonts":"child:parent-this:3:true","eventCounts":"child:parent-this:3:true","highlight":"child:parent-this:3:true","registry":"child:parent-this:3:true"}}"#
    );
}
