use url::Url;

use super::FixtureError;
use crate::{
    JsRuntime, JsRuntimeOwner,
    dom::native::{DomHost, NativeDom},
    page_task_queue::PageTaskQueueTestHarness,
    script_vm::{ScriptVmDefaultWorldBootstrap, StandaloneScriptVmHarness},
};

pub struct ScriptVmFixture {
    harness: StandaloneScriptVmHarness,
    js_runtime: JsRuntimeOwner,
    baseline_live_isolates: u64,
}

impl ScriptVmFixture {
    pub fn new_html(markup: &str) -> Result<Self, FixtureError> {
        Self::new_html_at("https://renderer-test.invalid/", markup)
    }

    pub fn new_html_at(url: &str, markup: &str) -> Result<Self, FixtureError> {
        let document = moli_parser::HtmlParser::SCRIPTING_ENABLED.parse(
            Url::parse(url).map_err(FixtureError::from_display)?,
            markup.to_owned(),
        );
        Self::from_dom_host(DomHost::from_dom(document))
    }

    pub fn new_empty_document_at(url: &str) -> Result<Self, FixtureError> {
        let document = NativeDom::new(Url::parse(url).map_err(FixtureError::from_display)?);
        Self::from_dom_host(DomHost::from_dom(document))
    }

    fn from_dom_host(dom_host: DomHost) -> Result<Self, FixtureError> {
        let js_runtime = JsRuntime::initialize();
        let baseline_live_isolates = js_runtime
            .document_isolate_accounting_for_diagnostics()
            .live;
        let queue = PageTaskQueueTestHarness::new();
        let residence = queue.residence();
        let mut harness = ScriptVmDefaultWorldBootstrap::standalone_from_dom_host_for_test(
            dom_host,
            queue.owner_attached_runtime_page_task_sender_for_test(),
            queue.parser_boundary_sender(),
        )
        .map_err(|error| FixtureError::from_display(&error.0))?
        .finish()
        .map_err(|error| FixtureError::from_display(&error.0))?;
        harness.install_page_task_residence_for_executor_test(residence);
        Ok(Self {
            harness,
            js_runtime,
            baseline_live_isolates,
        })
    }

    pub fn eval_json(&mut self, source: &str) -> Result<String, FixtureError> {
        self.harness
            .eval(source)
            .map_err(FixtureError::from_display)
    }

    pub fn eval_undefined(&mut self, source: &str) -> Result<(), FixtureError> {
        self.harness
            .exec(source, None)
            .map_err(FixtureError::from_display)
    }

    pub fn materialize_single_child_default_realm(
        &mut self,
        message: &str,
    ) -> Result<(), FixtureError> {
        self.harness
            .materialize_single_child_default_realm_for_test_support(message)
            .map_err(FixtureError::from_display)
    }

    pub fn close(self) -> Result<(), FixtureError> {
        let Self {
            harness,
            js_runtime,
            baseline_live_isolates,
        } = self;
        drop(harness);
        let diagnostics = js_runtime.document_isolate_accounting_for_diagnostics();
        if diagnostics.live != baseline_live_isolates {
            return Err(FixtureError(format!(
                "renderer fixture retained {} document isolate(s)",
                diagnostics.live.saturating_sub(baseline_live_isolates)
            )));
        }
        drop(js_runtime);
        Ok(())
    }
}
