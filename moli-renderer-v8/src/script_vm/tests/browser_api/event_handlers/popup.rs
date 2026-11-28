use super::*;

#[tokio::test]
async fn popup_content_handler_timers_retire_with_the_popup() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_page_task_executor_test_vm_with_loader(
        "https://popup-content-handler-timer.test/",
        &loader,
    );
    assert_eq!(
        vm.eval(
            r#"
(() => {
  globalThis.__popupContentTimerCalls = 0;
  globalThis.__openerContentTimerDone = false;
  const popup = open();
  const button = popup.document.createElement('button');
  popup.document.body.appendChild(button);
  button.setAttribute('onclick', `
    setTimeout(() => ++opener.__popupContentTimerCalls, 50);
  `);
  const compiled = typeof button.onclick;
  button.click();
  popup.close();
  setTimeout(() => { __openerContentTimerDone = true; }, 100);
  return compiled;
})()
"#,
        )
        .expect("popup content handler timer probe should evaluate"),
        "function"
    );
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "String(__openerContentTimerDone)",
        "true",
        "opener timer after popup close",
    )
    .await;
    assert_eq!(vm.eval("String(__popupContentTimerCalls)").unwrap(), "0");
}
