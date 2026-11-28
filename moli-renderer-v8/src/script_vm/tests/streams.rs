use super::*;

mod compression;
mod transform_finish;

fn stream_test_vm() -> StandaloneScriptVmHarness {
    new_storage_test_vm("https://stream-runtime.test/")
}
