use super::*;

#[test]
fn document_last_modified_uses_source_time_and_readonly_document_accessor() {
    let environment = moli_v8_platform::ProcessEnvironmentOwner::default();
    let mut vm = new_storage_test_vm("https://document-last-modified.test/");
    vm.document_runtime
        .set_document_source_last_modified(Some(5_025_000.0));
    environment.set_timezone(Some("Asia/Shanghai")).unwrap();

    let result = vm
        .eval(
            r#"
(() => {
  const descriptor = Object.getOwnPropertyDescriptor(Document.prototype, "lastModified");
  return JSON.stringify({
    value: document.lastModified,
    own: Object.prototype.hasOwnProperty.call(document, "lastModified"),
    descriptor: [
      typeof descriptor.get,
      descriptor.set === undefined,
      descriptor.enumerable,
      descriptor.configurable
    ]
  });
})()
"#,
        )
        .expect("document lastModified should evaluate");

    assert_eq!(
        result,
        r#"{"value":"01/01/1970 09:23:45","own":false,"descriptor":["function",true,true,true]}"#
    );
}
