use moli_renderer_v8::test_support::{PageVmFixture, ScriptVmFixture};

fn main() {
    let fixture = ScriptVmFixture::new_html("<p>private</p>").unwrap();
    let _ = fixture.vm;
    let _ = fixture.page_vm;
    let _ = fixture.task_queue;
    let _ = fixture.owner_id;
    let _ = fixture.sender;

    let page = PageVmFixture::new_html_at("https://example.test", "<p>private</p>").unwrap();
    let _ = page.page_vm;
    let _ = page.task_queue;
    let _ = page.page_id;
    let _ = page.owner_id;
    let _ = page.runtime_hooks;
}
