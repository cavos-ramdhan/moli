use super::*;

#[test]
fn stable_both_edges_preserve_numeric_layout_and_scroll_ranges() {
    let mut vm = new_storage_test_vm("https://both-edges-numeric-layout.test/");
    vm.eval(
        r#"
        (() => {
          if (!document.documentElement) {
            document.appendChild(document.createElement("html"));
          }
          if (!document.body) {
            document.documentElement.appendChild(document.createElement("body"));
          }
          document.documentElement.style.margin = "0";
          document.body.style.margin = "0";
          document.body.innerHTML = ["block", "flex", "grid"].map(display => `
            <div id="${display}" style="display:${display};width:200px;height:100px;overflow:scroll;scrollbar-gutter:stable both-edges">
              <div style="width:100%;height:100%"></div>
            </div>`).join("") + `
            <div id="overflow" style="width:200px;height:100px;overflow:scroll;scrollbar-gutter:stable both-edges">
              <div style="width:400px;height:200px"></div>
            </div>`;
        })()
        "#,
    )
    .expect("both-edge numeric layout fixture should initialize");
    publish_layout_for_test(&mut vm);

    assert_eq!(
        vm.eval(
            r#"
            JSON.stringify(["block", "flex", "grid", "overflow"].map(id => {
              const scroller = document.getElementById(id);
              const child = scroller.firstElementChild;
              return [
                scroller.clientWidth,
                scroller.clientHeight,
                scroller.scrollWidth,
                scroller.scrollHeight,
                child.offsetWidth,
                child.offsetHeight,
              ];
            }))
            "#,
        )
        .expect("both-edge numeric layout metrics should evaluate"),
        "[[170,85,170,85,170,85],[170,85,170,85,170,85],[170,85,170,85,170,85],[170,85,400,200,400,200]]"
    );
}

#[test]
fn selection_to_string_uses_rendered_native_range_projection() {
    let mut vm = new_storage_test_vm("https://selection-rendered-string.test/");

    vm
        .eval(
            r##"
(() => {
  const root = document.createElement("div");
  (document.body || document.documentElement || document).appendChild(root);
  const selection = getSelection();

  function selectedStringFor(range) {
    selection.removeAllRanges();
    selection.addRange(range);
    return selection.toString();
  }

  const p = document.createElement("div");
  p.append("\n");
  const hiddenStyle = document.createElement("style");
  hiddenStyle.style.display = "none";
  hiddenStyle.textContent = "hidden";
  const visibleStyle = document.createElement("style");
  visibleStyle.style.display = "block";
  visibleStyle.textContent = "style   text\nline";
  const hiddenScript = document.createElement("script");
  hiddenScript.textContent = "hiddenScript()";
  const visibleScript = document.createElement("script");
  visibleScript.style.display = "block";
  visibleScript.textContent = "function x() {\n  return 1;\n}";
  const pre = document.createElement("pre");
  pre.textContent = "PASS";
  p.append(hiddenStyle, visibleStyle, "\n", hiddenScript, "\n", visibleScript, "\n", pre);
  root.appendChild(p);

  const table = document.createElement("table");
  table.innerHTML = "<tr><td id=left>Foo</td><td id=right>Hello</td></tr>";
  root.appendChild(table);
  const rangeFromElementEnd = document.createRange();
  rangeFromElementEnd.setStart(table.querySelector("#left"), 1);
  rangeFromElementEnd.setEnd(table.querySelector("#right").firstChild, 4);

  const basic = document.createElement("div");
  basic.innerHTML = "\n  a<span style='user-select: none;'>b</span>c\n";
  const nested = document.createElement("div");
  nested.innerHTML = "\n  start <span style='user-select: none;'>unselectable <strong>nested</strong> text</span> end\n";
  const container = document.createElement("div");
  container.style.userSelect = "none";
  container.innerHTML = "<span style='user-select: text;'>selectable</span> unselectable <span style='user-select: text;'>text</span>";
  const contentHidden = document.createElement("div");
  contentHidden.setAttribute("style", "content-visibility: hidden");
  contentHidden.textContent = "hidden content";
  const inlineWhitespace = document.createElement("div");
  inlineWhitespace.append("alpha\n  ", Object.assign(document.createElement("span"), {
    textContent: "\n beta\n"
  }), "\n gamma");
  root.append(basic, nested, container, contentHidden, inlineWhitespace);
globalThis.__readFixture = () => {
  const scriptStyleRange = document.createRange();
  scriptStyleRange.selectNode(p);
  const scriptStyle = selectedStringFor(scriptStyleRange).replace(/\r\n/g, "\n");
  const fromElementEnd = selectedStringFor(rangeFromElementEnd).trim();
  function selectContents(node) {
    const range = document.createRange();
    range.selectNodeContents(node);
    return selectedStringFor(range);
  }

  return [
    scriptStyle,
    fromElementEnd,
    selectContents(basic),
    selectContents(nested),
    selectContents(container),
    selectContents(contentHidden),
    selectContents(inlineWhitespace)
  ].join("|");
};
})()
"##,
        )
        .expect("selection rendered string probe should evaluate");
    vm.publish_layout_for_test()
        .expect("publish prepared fixture");
    let result = vm
        .eval("__readFixture()")
        .expect("selection rendered string probe should evaluate");

    assert_eq!(
        result,
        "\nstyle text line\nfunction x() { return 1; }\n\nPASS|Hell|ac|start  end|selectabletext||alpha beta gamma"
    );
}
#[test]
fn selection_only_applies_inert_attribute_to_html_elements() {
    let mut vm = new_storage_test_vm("https://selection-html-inert-namespace.test/");

    vm.eval(
        r#"
(() => {
  const html = document.documentElement || document.appendChild(document.createElement('html'));
  const body = document.body || html.appendChild(document.createElement('body'));
  const root = document.createElement('div');
  body.appendChild(root);
  const selection = getSelection();
  const mathml = 'http://www.w3.org/1998/Math/MathML';

  const selectedText = element => {
    selection.removeAllRanges();
    selection.selectAllChildren(element);
    return selection.toString();
  };
  const mathWithText = text => {
    const math = document.createElementNS(mathml, 'math');
    const mi = document.createElementNS(mathml, 'mi');
    mi.textContent = text;
    math.appendChild(mi);
    return { math, mi };
  };

  const own = mathWithText('math own');
  own.math.setAttribute('inert', '');
  own.mi.setAttribute('inert', '');
  root.appendChild(own.math);

  const nested = mathWithText('math ancestors');
  nested.math.setAttribute('inert', '');
  nested.mi.setAttribute('inert', '');
  root.appendChild(nested.math);

  const htmlChild = document.createElement('span');
  htmlChild.textContent = 'html child';
  htmlChild.inert = true;
  root.appendChild(htmlChild);

  const htmlAncestor = document.createElement('div');
  htmlAncestor.inert = true;
  const inherited = mathWithText('html ancestor');
  htmlAncestor.appendChild(inherited.math);
  root.appendChild(htmlAncestor);

globalThis.__readFixture = () => {
  return [
    selectedText(own.math),
    selectedText(nested.math),
    selectedText(htmlChild),
    selectedText(htmlAncestor)
  ].join('|');
};
})()
"#,
    )
    .expect("Selection inert namespace probe should evaluate");
    vm.publish_layout_for_test()
        .expect("publish prepared fixture");
    let result = vm
        .eval("__readFixture()")
        .expect("Selection inert namespace probe should evaluate");

    assert_eq!(result, "math own|math ancestors||");
}
