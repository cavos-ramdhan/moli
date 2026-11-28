use super::*;

#[test]
fn xpath_compiled_expressions_preserve_namespaces_brands_and_realms() {
    let mut vm = new_parsed_test_vm(
        "https://xpath-expression.test/",
        "<html><body></body></html>",
    );
    assert_eq!(
        vm.eval(include_str!("xpath_compiled_expressions.js"))
            .expect("compiled XPath expression fixture should evaluate"),
        "true"
    );
}

#[test]
fn xpath_evaluation_uses_context_document_after_resolver_callbacks() {
    let mut vm = new_parsed_test_vm("https://xpath-context.test/", "<html><body></body></html>");
    assert_eq!(
        vm.eval(include_str!("xpath_context_documents.js"))
            .expect("XPath context document fixture should evaluate"),
        "true"
    );
}

#[test]
fn document_xpath_resolver_uses_callback_relevant_realm() {
    let mut vm = new_parsed_test_vm(
        "https://document-xpath-resolver-realm.test/",
        r#"<html><body><svg id="target"></svg></body></html>"#,
    );

    vm.eval(
        r#"
(() => {
  const iframe = document.createElement("iframe");
  iframe.srcdoc = "<!doctype html><html><body></body></html>";
  document.body.appendChild(iframe);
  globalThis.__xpathResolverRealmFrame = iframe;
  return "ready";
})()
"#,
    )
    .expect("cross-Realm XPath resolver setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();

    let result = vm
        .eval(
            r#"
(() => {
  const other = globalThis.__xpathResolverRealmFrame.contentWindow;
  const expression = "//svg:svg";
  const missingOperation = new other.Object();
  let reported = null;
  const onError = event => {
    reported = {
      relevantTypeError:
        event.error instanceof other.TypeError &&
        !(event.error instanceof TypeError),
      targetIsResolverWindow: event.currentTarget === other
    };
    event.preventDefault();
  };
  other.addEventListener("error", onError);
  let evaluationFailure;
  try {
    document.evaluate(expression, document, missingOperation);
    evaluationFailure = "ok";
  } catch (error) {
    evaluationFailure = {
      name: error.name,
      evaluatorRealm:
        error instanceof DOMException &&
        !(error instanceof other.DOMException)
    };
  }
  other.removeEventListener("error", onError);

  globalThis.__xpathResolverExpectedRealm = other;
  globalThis.__xpathResolverCallFacts = [];
  const crossRealmCallable = other.Function(
    "prefix",
    `"use strict";
     parent.__xpathResolverCallFacts = [
       this === undefined,
       globalThis === parent.__xpathResolverExpectedRealm,
       prefix
     ];
     return "http://www.w3.org/2000/svg";`
  );
  const resolved = document.evaluate(
    expression,
    document,
    crossRealmCallable,
    XPathResult.FIRST_ORDERED_NODE_TYPE
  ).singleNodeValue;

  return JSON.stringify({
    evaluationFailure,
    reported,
    resolvedId: resolved && resolved.id,
    callFacts: globalThis.__xpathResolverCallFacts
  });
})()
"#,
        )
        .expect("cross-Realm XPath resolver invocation should evaluate");

    assert_eq!(
        result,
        r#"{"evaluationFailure":{"name":"NamespaceError","evaluatorRealm":true},"reported":{"relevantTypeError":true,"targetIsResolverWindow":true},"resolvedId":"target","callFacts":[true,true,"svg"]}"#
    );
}
