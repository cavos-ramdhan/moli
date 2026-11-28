use super::*;

#[tokio::test]
async fn text_control_selection_mutations_queue_select_event() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://forms-selection-select-event.test/",
        &loader,
    );
    macro_rules! advance_until_select_event_count {
        ($expected:expr, $context:literal) => {{
            for _ in 0..8 {
                if vm
                    .eval("globalThis.__textControlSelectEvents.length")
                    .expect("text control select event count should evaluate")
                    == $expected.to_string()
                {
                    break;
                }
                if !vm
                    .run_one_oldest_ready_page_task_executor_turn(&loader)
                    .await
                    .expect($context)
                {
                    break;
                }
            }
        }};
    }

    let result = vm
        .eval(
            r#"
            (() => {
              const input = document.createElement('input');
              input.type = 'text';
              input.value = 'foobar';
              globalThis.__textControlSelectInput = input;
              globalThis.__textControlSelectEvents = [];
              input.addEventListener('select', (event) => {
                globalThis.__textControlSelectEvents.push([
                  event.type,
                  event.isTrusted,
                  event.bubbles,
                  event.cancelable,
                  input.selectionStart,
                  input.selectionEnd
                ].join(':'));
              });

              input.setSelectionRange(0, input.value.length);
              return [
                globalThis.__textControlSelectEvents.length,
                input.selectionStart,
                input.selectionEnd
              ].join(':');
            })()
            "#,
        )
        .expect("selection mutation setup should evaluate");

    assert_eq!(result, "0:0:6");
    advance_until_select_event_count!(1, "wait driver should advance queued select event");
    assert_eq!(
        vm.eval("globalThis.__textControlSelectEvents.join('|')")
            .expect("queued select event log should evaluate"),
        "select:true:true:false:0:6"
    );

    let result = vm
        .eval(
            r#"
            (() => {
              const input = globalThis.__textControlSelectInput;
              globalThis.__textControlSelectEvents = [];
              input.setRangeText('xy', 0, 3, 'select');
              return [
                globalThis.__textControlSelectEvents.length,
                input.value,
                input.selectionStart,
                input.selectionEnd
              ].join(':');
            })()
            "#,
        )
        .expect("setRangeText select-event setup should evaluate");

    assert_eq!(result, "0:xybar:0:2");
    advance_until_select_event_count!(
        1,
        "wait driver should advance queued setRangeText select event"
    );
    assert_eq!(
        vm.eval("globalThis.__textControlSelectEvents.join('|')")
            .expect("queued setRangeText select event log should evaluate"),
        "select:true:true:false:0:2"
    );

    let result = vm
        .eval(
            r#"
            (() => {
              const input = globalThis.__textControlSelectInput;
              globalThis.__textControlSelectEvents = [];
              input.setSelectionRange(1, 3);
              input.setSelectionRange(2, 4);
              return [
                globalThis.__textControlSelectEvents.length,
                input.selectionStart,
                input.selectionEnd
              ].join(':');
            })()
            "#,
        )
        .expect("coalesced select-event setup should evaluate");

    assert_eq!(result, "0:2:4");
    advance_until_select_event_count!(1, "wait driver should advance coalesced select event");
    assert_eq!(
        vm.eval("globalThis.__textControlSelectEvents.join('|')")
            .expect("coalesced select event log should evaluate"),
        "select:true:true:false:2:4"
    );

    let result = vm
        .eval(
            r#"
            (() => {
              const input = globalThis.__textControlSelectInput;
              globalThis.__textControlSelectEvents = [];
              input.selectionStart = 1;
              input.selectionDirection = 'backward';
              return [
                globalThis.__textControlSelectEvents.length,
                input.selectionStart,
                input.selectionEnd,
                input.selectionDirection
              ].join(':');
            })()
            "#,
        )
        .expect("selection accessor select-event setup should evaluate");

    assert_eq!(result, "0:1:4:backward");
    advance_until_select_event_count!(1, "wait driver should advance accessor select event");
    assert_eq!(
        vm.eval("globalThis.__textControlSelectEvents.join('|')")
            .expect("accessor select event log should evaluate"),
        "select:true:true:false:1:4"
    );

    let result = vm
        .eval(
            r#"
            (() => {
              const input = globalThis.__textControlSelectInput;
              globalThis.__textControlSelectEvents = [];
              input.select();
              return [
                globalThis.__textControlSelectEvents.length,
                input.selectionStart,
                input.selectionEnd
              ].join(':');
            })()
            "#,
        )
        .expect("select() async select-event setup should evaluate");

    assert_eq!(result, "0:0:5");
    advance_until_select_event_count!(1, "wait driver should advance select() select event");
    assert_eq!(
        vm.eval("globalThis.__textControlSelectEvents.join('|')")
            .expect("select() select event log should evaluate"),
        "select:true:true:false:0:5"
    );

    let result = vm
        .eval(
            r#"
            (() => {
              const input = globalThis.__textControlSelectInput;
              globalThis.__textControlSelectEvents = [];
              input.select();
              return [
                globalThis.__textControlSelectEvents.length,
                input.selectionStart,
                input.selectionEnd
              ].join(':');
            })()
            "#,
        )
        .expect("repeated select() async select-event setup should evaluate");

    assert_eq!(result, "0:0:5");
    let _ = vm
        .run_one_oldest_ready_page_task_executor_turn(&loader)
        .await
        .expect("wait driver should check repeated select() select event");
    assert_eq!(
        vm.eval("globalThis.__textControlSelectEvents.join('|')")
            .expect("repeated select() select event log should evaluate"),
        ""
    );
}
#[tokio::test]
async fn text_control_clone_resets_selection_but_still_queues_select_event() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://forms-selection-clone.test/",
        &loader,
    );

    let result = vm
        .eval(
            r#"
            (() => {
              const input = document.createElement('input');
              input.type = 'text';
              input.value = 'foobar';
              input.setSelectionRange(2, 4, 'backward');

              const textarea = document.createElement('textarea');
              textarea.value = 'foobar';
              textarea.setSelectionRange(1, 5, 'forward');

              const inputClone = input.cloneNode(true);
              const textareaClone = textarea.cloneNode(true);
              globalThis.__textControlInputClone = inputClone;
              globalThis.__textControlTextareaClone = textareaClone;
              globalThis.__textControlCloneSelectEvents = [];
              globalThis.__textControlCloneSelectionEvents = [];
              inputClone.addEventListener('selectionchange', () => {
                globalThis.__textControlCloneSelectionEvents.push('input');
              });
              textareaClone.addEventListener('selectionchange', () => {
                globalThis.__textControlCloneSelectionEvents.push('textarea');
              });
              inputClone.addEventListener('select', (event) => {
                globalThis.__textControlCloneSelectEvents.push([
                  'input',
                  event.isTrusted,
                  event.bubbles,
                  event.cancelable,
                  inputClone.selectionStart,
                  inputClone.selectionEnd
                ].join(':'));
              });
              textareaClone.addEventListener('select', (event) => {
                globalThis.__textControlCloneSelectEvents.push([
                  'textarea',
                  event.isTrusted,
                  event.bubbles,
                  event.cancelable,
                  textareaClone.selectionStart,
                  textareaClone.selectionEnd
                ].join(':'));
              });

              const beforeInput = `${inputClone.selectionStart}:${inputClone.selectionEnd}`;
              const beforeTextarea = `${textareaClone.selectionStart}:${textareaClone.selectionEnd}`;
              inputClone.setSelectionRange(0, inputClone.value.length);
              textareaClone.selectionEnd = textareaClone.value.length;
              const afterInput = `${inputClone.selectionStart}:${inputClone.selectionEnd}`;
              const afterTextarea = `${textareaClone.selectionStart}:${textareaClone.selectionEnd}`;

              return [
                `${inputClone.value}:${beforeInput}:${afterInput}:${inputClone.selectionDirection}`,
                `${textareaClone.value}:${beforeTextarea}:${afterTextarea}:${textareaClone.selectionDirection}`,
                globalThis.__textControlCloneSelectEvents.length,
                globalThis.__textControlCloneSelectionEvents.join(',')
              ].join('|');
            })()
            "#,
        )
        .expect("text control clone setup should evaluate");

    assert_eq!(result, "foobar:0:0:0:6:none|foobar:0:0:0:6:none|0|");
    for _ in 0..8 {
        if vm
            .eval("globalThis.__textControlCloneSelectEvents.length")
            .expect("clone select event count should evaluate")
            == "2"
            && vm
                .eval("globalThis.__textControlCloneSelectionEvents.length")
                .expect("clone selectionchange event count should evaluate")
                == "2"
        {
            break;
        }
        if !vm
            .run_one_oldest_ready_page_task_executor_turn(&loader)
            .await
            .expect("wait driver should advance queued clone select events")
        {
            break;
        }
    }
    assert_eq!(
        vm.eval("globalThis.__textControlCloneSelectEvents.join('|')")
            .expect("queued clone select event log should evaluate"),
        "input:true:true:false:0:6|textarea:true:true:false:0:6"
    );
    assert_eq!(
        vm.eval("globalThis.__textControlCloneSelectionEvents.join('|')")
            .expect("queued clone selectionchange event log should evaluate"),
        "input|textarea"
    );
}
#[tokio::test]
async fn text_control_selectionchange_bubbles_within_shadow_and_exec_delete_targets_document() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_storage_page_task_executor_test_vm_with_loader(
        "https://forms-selectionchange-shadow-text-control.test/",
        &loader,
    );

    let result = vm
        .eval(
            r#"
(() => {
  const host = document.createElement('div');
  (document.body || document.documentElement || document).append(host);
  const shadow = host.attachShadow({ mode: 'open' });
  const input = document.createElement('input');
  input.value = 'hello';
  shadow.append(input);
  globalThis.__shadowTextControl = input;
  globalThis.__shadowTextControlInputEvents = [];
  globalThis.__shadowTextControlRootEvents = [];
  globalThis.__shadowTextControlDocumentEvents = [];
  input.addEventListener('selectionchange', event => {
    globalThis.__shadowTextControlInputEvents.push(
      [event.target === input, event.bubbles, event.cancelable, event.composed].join(',')
    );
  });
  shadow.addEventListener('selectionchange', event => {
    globalThis.__shadowTextControlRootEvents.push(event.target === input);
  });
  document.addEventListener('selectionchange', event => {
    globalThis.__shadowTextControlDocumentEvents.push(event.target === document ? 'document' : 'bubble');
  });
  input.focus();
  input.setSelectionRange(0, 1);
  return [
    input.selectionStart,
    input.selectionEnd,
    globalThis.__shadowTextControlInputEvents.length,
    globalThis.__shadowTextControlDocumentEvents.length
  ].join('|');
})()
"#,
        )
        .expect("shadow text control selectionchange setup should evaluate");

    assert_eq!(result, "0|1|0|0");
    for _ in 0..8 {
        if vm
            .eval("globalThis.__shadowTextControlRootEvents.length")
            .expect("shadow root selectionchange event count should evaluate")
            == "1"
        {
            break;
        }
        if !vm
            .run_one_oldest_ready_page_task_executor_turn(&loader)
            .await
            .expect("wait driver should advance queued shadow selectionchange")
        {
            break;
        }
    }
    assert_eq!(
        vm.eval(
            "[__shadowTextControlInputEvents, __shadowTextControlRootEvents, __shadowTextControlDocumentEvents].join('|')",
        )
        .expect("shadow selectionchange event log should evaluate"),
        "true,true,false,false|true|"
    );

    let result = vm
        .eval(
            r#"
(() => {
  const input = globalThis.__shadowTextControl;
  globalThis.__shadowTextControlInputEvents = [];
  globalThis.__shadowTextControlRootEvents = [];
  globalThis.__shadowTextControlDocumentEvents = [];
  input.setSelectionRange(5, 5);
  return [input.selectionStart, input.selectionEnd].join('|');
})()
"#,
        )
        .expect("shadow text control caret setup should evaluate");
    assert_eq!(result, "5|5");
    for _ in 0..8 {
        if vm
            .eval("globalThis.__shadowTextControlRootEvents.length")
            .expect("shadow root selectionchange pre-delete count should evaluate")
            == "1"
        {
            break;
        }
        if !vm
            .run_one_oldest_ready_page_task_executor_turn(&loader)
            .await
            .expect("wait driver should advance caret selectionchange")
        {
            break;
        }
    }

    let result = vm
        .eval(
            r#"
(() => {
  const input = globalThis.__shadowTextControl;
  globalThis.__shadowTextControlInputEvents = [];
  globalThis.__shadowTextControlDocumentEvents = [];
  const returned = document.execCommand('delete');
  return [
    returned,
    input.value,
    input.selectionStart,
    input.selectionEnd,
    globalThis.__shadowTextControlInputEvents.length,
    globalThis.__shadowTextControlDocumentEvents.length
  ].join('|');
})()
"#,
        )
        .expect("shadow text control execCommand delete should evaluate");

    assert_eq!(result, "true|hell|4|4|0|0");
    for _ in 0..8 {
        if vm
            .eval("globalThis.__shadowTextControlDocumentEvents.length")
            .expect("document selectionchange delete count should evaluate")
            == "1"
        {
            break;
        }
        if !vm
            .run_one_oldest_ready_page_task_executor_turn(&loader)
            .await
            .expect("wait driver should advance document selectionchange")
        {
            break;
        }
    }
    assert_eq!(
        vm.eval(
            "globalThis.__shadowTextControlInputEvents.length + '|' + globalThis.__shadowTextControlDocumentEvents.join(',')",
        )
        .expect("document selectionchange delete log should evaluate"),
        "0|document"
    );
}

#[test]
fn exec_command_insert_html_matches_chromium_text_control_matrix() {
    let mut vm = new_storage_test_vm("https://exec-command-insert-html-matrix.test/");
    let failures = vm
        .eval(include_str!(
            "../../../../tests/fixtures/exec-command-insert-html.js"
        ))
        .expect("InsertHTML text control matrix should evaluate");
    assert_eq!(
        failures, "[]",
        "InsertHTML compatibility failures: {failures}"
    );
}
