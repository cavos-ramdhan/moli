use moli_renderer_v8::test_support::ScriptVmFixture;

fn main() {
    let fixture = ScriptVmFixture::new_html("<p>private</p>").unwrap();
    let _ = fixture.vm;
    let _ = fixture.page_vm;
    let _ = fixture.task_queue;
    let _ = fixture.owner_id;
    let _ = fixture.sender;
}
