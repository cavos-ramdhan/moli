use super::*;

#[test]
fn main_document_large_static_nodelist_indices_survive_isolate_gc() {
    let markup = format!(
        "<!doctype html><html><body>{}</body></html>",
        "<span class=hit></span>".repeat(1_100)
    );
    let mut vm = new_parsed_test_vm("https://example.test/", &markup);

    vm.eval("globalThis.__largeStaticNodes = document.querySelectorAll('.hit')")
        .expect("large static NodeList should be retained across turns");
    vm.collect_renderer_document_isolate_garbage()
        .expect("document isolate garbage collection should run");

    let result = vm
        .eval(
            r#"
(() => {
  let nodeTypeSum = 0;
  for (let index = 0; index < __largeStaticNodes.length; index++) {
    const node = __largeStaticNodes[index];
    if (node === undefined) return `missing:${index}`;
    nodeTypeSum += node.nodeType;
  }
  return `${__largeStaticNodes.length}|${nodeTypeSum}|${__largeStaticNodes[0] === __largeStaticNodes[0]}`;
})()
"#,
        )
        .expect("large static NodeList iteration after GC should evaluate");

    assert_eq!(result, "1100|1100|true");
}

#[test]
fn globally_disabled_fragment_parsers_parse_noscript_markup() {
    let mut vm = new_storage_html_test_vm("https://disabled-fragment-noscript.test/");
    vm.set_script_execution_disabled(true);

    let result = vm
        .eval(
            r#"
(() => {
  const root = document.body || document.documentElement || document;
  const inner = document.createElement("div");
  inner.innerHTML = "<noscript><span id=inner-fallback></span></noscript>";
  root.appendChild(inner);

  const unsafe = document.createElement("div");
  unsafe.setHTMLUnsafe("<noscript><span id=unsafe-fallback></span></noscript>");
  root.appendChild(unsafe);

  return [
    document.getElementById("inner-fallback") !== null,
    document.getElementById("unsafe-fallback") !== null
  ].join("|");
})()
"#,
        )
        .expect("globally disabled fragment noscript probe should evaluate");

    assert_eq!(result, "true|true");
}
