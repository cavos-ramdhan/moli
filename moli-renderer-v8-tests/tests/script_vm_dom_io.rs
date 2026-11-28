use moli_renderer_v8::test_support::ScriptVmFixture;

fn new_storage_test_vm(url: &str) -> ScriptVmFixture {
    ScriptVmFixture::new_empty_document_at(url).unwrap()
}

fn new_parsed_test_vm(url: &str, markup: &str) -> ScriptVmFixture {
    ScriptVmFixture::new_html_at(url, markup).unwrap()
}

#[path = "script_vm_dom_io/detached.rs"]
mod detached;
#[path = "script_vm_dom_io/live_document.rs"]
mod live_document;
