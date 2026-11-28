use super::*;

#[test]
fn child_shadow_root_legacy_wpt_attributes_and_methods() {
    let mut vm = new_storage_test_vm("https://child-shadow-root-legacy-wpt.test/");

    let result = eval_with_layout_publications(
        &mut vm,
        r#"
(function* () {
  const frame = document.createElement('iframe');
  (document.body || document.documentElement || document).appendChild(frame);
  const doc = frame.contentWindow.document;
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const shadow = host.attachShadow({ mode: 'open' });
  const input = doc.createElement('input');
  shadow.appendChild(input);
  input.focus();
  const activeTag = shadow.activeElement && shadow.activeElement.tagName;

  const span = doc.createElement('span');
  span.innerHTML = 'Some text';
  shadow.appendChild(span);
  const innerBefore = shadow.innerHTML.toLowerCase();
  shadow.innerHTML = '<input type="text" id="inputId"><div id="divId">new text</div>';
  const innerAfter = shadow.innerHTML.toLowerCase();

  const styleHost = doc.createElement('div');
  doc.body.appendChild(styleHost);
  const styleRoot = styleHost.attachShadow({ mode: 'open' });
  const emptyStyleLength = styleRoot.styleSheets.length;
  styleRoot.appendChild(doc.createElement('style'));
  const styleLength = styleRoot.styleSheets.length;

  const selectionHost = doc.createElement('div');
  doc.body.appendChild(selectionHost);
  const selectionRoot = selectionHost.attachShadow({ mode: 'open' });
  const selected = doc.createElement('span');
  selected.innerHTML = 'Some text';
  selectionRoot.appendChild(selected);
  const range = doc.createRange();
  range.setStart(selected.firstChild, 0);
  range.setEnd(selected.firstChild, 3);
  const selection = selectionRoot.getSelection();
  selection.removeAllRanges();
  selection.addRange(range);
yield; // Publish this scene before reading its geometry.
  const selectedText = selectionRoot.getSelection().toString();

  let cloneError = '';
  try {
    selectionRoot.cloneNode();
  } catch (error) {
    cloneError = error.name + ':' + error.code;
  }

  return [
    activeTag,
    innerBefore,
    innerAfter,
    shadow.querySelector('#inputId') && shadow.querySelector('#inputId').id,
    emptyStyleLength,
    styleLength,
    selectedText,
    cloneError
  ].join('|');
})()
"#,
    )
    .expect("child ShadowRoot legacy WPT surface should evaluate");

    assert_eq!(
        result,
        "INPUT|<input><span>some text</span>|<input type=\"text\" id=\"inputid\"><div id=\"divid\">new text</div>|inputId|0|1|Som|NotSupportedError:9"
    );
}

#[test]
fn shadow_point_queries_hit_text_slotted_into_a_modal_dialog() {
    let mut vm = new_parsed_test_vm(
        "https://shadow-modal-point-query.test/",
        r#"<!doctype html><div id="host">MMMM</div>"#,
    );
    vm.eval(
        r#"
const host = document.getElementById('host');
const shadow = host.attachShadow({mode: 'open'});
shadow.innerHTML = `
  <style>dialog { inset: 30px auto auto 30px; margin: 0; border: 0; padding: 8px; font: 36px monospace; }</style>
  <dialog id="modal"><slot style="display: contents"></slot></dialog>`;
shadow.querySelector('dialog').showModal();
"#,
    )
    .expect("modal dialog should open");
    publish_layout_for_test(&mut vm);

    let result = vm
        .eval(
            r#"
const range = document.createRange();
range.selectNodeContents(host.firstChild);
const rect = range.getBoundingClientRect();
const x = rect.x + rect.width / 2, y = rect.y + rect.height / 2;
JSON.stringify([
  shadow.elementFromPoint(x, y)?.id,
  shadow.elementsFromPoint(x, y).map(element => element.id || element.localName)
]);
"#,
        )
        .expect("slotted text point queries should evaluate");

    assert_eq!(result, r#"["host",["modal","html"]]"#);
}
