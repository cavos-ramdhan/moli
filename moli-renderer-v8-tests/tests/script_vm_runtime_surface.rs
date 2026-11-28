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

#[path = "script_vm_runtime_surface/public_eval_surface.rs"]
mod public_eval_surface;

#[path = "script_vm_runtime_surface/public_eval_residual.rs"]
mod public_eval_residual;

#[path = "script_vm_runtime_surface/public_eval_residual2.rs"]
mod public_eval_residual2;

#[path = "script_vm_runtime_surface/public_eval_residual3.rs"]
mod public_eval_residual3;

#[path = "script_vm_runtime_surface/public_eval_residual4.rs"]
mod public_eval_residual4;

#[path = "script_vm_runtime_surface/public_eval_residual5.rs"]
mod public_eval_residual5;

#[path = "script_vm_runtime_surface/streams.rs"]
mod streams;
