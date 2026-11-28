use moli_renderer_v8::test_support::ScriptVmFixture;

fn new_storage_test_vm(url: &str) -> ScriptVmFixture {
    ScriptVmFixture::new_empty_document_at(url).unwrap()
}

fn new_parsed_test_vm(url: &str, markup: &str) -> ScriptVmFixture {
    ScriptVmFixture::new_html_at(url, markup).unwrap()
}

fn new_storage_html_test_vm(url: &str) -> ScriptVmFixture {
    ScriptVmFixture::new_html_at(
        url,
        "<!doctype html><html><head></head><body></body></html>",
    )
    .unwrap()
}

#[path = "script_vm_dom_io/detached.rs"]
mod detached;
#[path = "script_vm_dom_io/event_range_storage.rs"]
mod event_range_storage;
#[path = "script_vm_dom_io/event_storage_surface.rs"]
mod event_storage_surface;
#[path = "script_vm_dom_io/fetch_byte_streams_and_observers.rs"]
mod fetch_byte_streams_and_observers;
#[path = "script_vm_dom_io/fetch_readable_streams_and_byob.rs"]
mod fetch_readable_streams_and_byob;
#[path = "script_vm_dom_io/fetch_transform_and_readable_streams.rs"]
mod fetch_transform_and_readable_streams;
#[path = "script_vm_dom_io/live_document.rs"]
mod live_document;
#[path = "script_vm_dom_io/public_dom_surface.rs"]
mod public_dom_surface;
#[path = "script_vm_dom_io/xhr_behavior.rs"]
mod xhr_behavior;
#[path = "script_vm_dom_io/xhr_surface.rs"]
mod xhr_surface;
