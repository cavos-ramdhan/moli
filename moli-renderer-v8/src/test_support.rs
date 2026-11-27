//! Opaque test-only renderer fixtures.

mod page_vm;
mod runtime;
mod script_vm;

pub use page_vm::PageVmFixture;
pub use runtime::RendererRuntimeFixture;
pub use script_vm::ScriptVmFixture;

#[derive(Debug)]
pub struct FixtureError(String);

impl std::fmt::Display for FixtureError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for FixtureError {}

impl FixtureError {
    pub(super) fn from_display(error: impl std::fmt::Display) -> Self {
        Self(error.to_string())
    }
}
