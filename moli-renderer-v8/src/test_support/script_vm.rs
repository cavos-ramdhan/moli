use url::Url;

use super::FixtureError;
use crate::{
    JsRuntime, JsRuntimeOwner,
    dom::native::{DomHost, NativeDom},
    page_task_queue::{PageTaskQueueTestHarness, RendererResourceCompletionTestHarness},
    script_vm::{ScriptVmDefaultWorldBootstrap, StandaloneScriptVmHarness},
};

pub struct ScriptVmFixture {
    harness: StandaloneScriptVmHarness,
    _resource_completions: RendererResourceCompletionTestHarness,
    storage_mutation_subscription: Option<crate::WebStorageMutationSubscription>,
    process_environment: moli_v8_platform::ProcessEnvironmentOwner,
    js_runtime: JsRuntimeOwner,
    document_isolate_lifetime: std::sync::Weak<()>,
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
        let process_environment = moli_v8_platform::ProcessEnvironmentOwner::default();
        let js_runtime = JsRuntime::initialize();
        let queue = PageTaskQueueTestHarness::new();
        let residence = queue.residence();
        let resource_completions = RendererResourceCompletionTestHarness::new();
        let mut harness = ScriptVmDefaultWorldBootstrap::standalone_from_dom_host_with_resource_completion_sender_for_test(
            dom_host,
            queue.owner_attached_runtime_page_task_sender_for_test(),
            queue.parser_boundary_sender(),
            resource_completions.sender(),
        )
        .map_err(|error| FixtureError::from_display(&error.0))?
        .finish()
        .map_err(|error| FixtureError::from_display(&error.0))?;
        harness.set_root_document_lifecycle(
            crate::runtime::RendererDocumentLifecycleJournalHandle::new_initial(
                crate::PageId::new_for_testing(1),
            ),
        );
        harness.bind_renderer_output_journal_for_test(
            crate::runtime::RendererTurnOutputJournal::new(
                crate::RendererOutputStreamIdentity::new_page_for_protocol_test(
                    crate::PageId::new_for_testing(1),
                ),
            ),
        );
        harness.install_page_task_residence_for_executor_test(residence);
        let document_isolate_lifetime = harness.document_isolate_lifetime_probe_for_diagnostics();
        Ok(Self {
            harness,
            _resource_completions: resource_completions,
            storage_mutation_subscription: None,
            process_environment,
            js_runtime,
            document_isolate_lifetime,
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

    pub fn publish_layout(&mut self) -> Result<(), FixtureError> {
        self.harness
            .publish_layout_for_test()
            .map(|_| ())
            .map_err(FixtureError::from_display)
    }

    pub fn refresh_layout(&mut self) -> Result<(), FixtureError> {
        let refreshed = self
            .harness
            .refresh_layout_snapshot_for_test(moli_layout::LayoutViewport::new(800, 600, 1.0))
            .map_err(FixtureError::from_display)?;
        if refreshed {
            Ok(())
        } else {
            Err(FixtureError(
                "layout refresh requires a connected document element".to_owned(),
            ))
        }
    }

    pub fn eval_with_layout_publications(&mut self, fixture: &str) -> Result<String, FixtureError> {
        self.harness
            .eval(&format!("globalThis.__layoutFixture = {fixture}"))
            .map_err(FixtureError::from_display)?;
        while self
            .harness
            .eval("globalThis.__layoutStep = __layoutFixture.next(); __layoutStep.done")
            .map_err(FixtureError::from_display)?
            == "false"
        {
            self.publish_layout()?;
        }
        self.harness
            .eval("__layoutStep.value")
            .map_err(FixtureError::from_display)
    }

    pub fn set_response_content_security_policies(&mut self, policies: &[String]) {
        self.harness
            .set_response_content_security_policies(policies);
    }

    pub fn drain_content_security_policy_violation_tasks(&mut self) -> usize {
        self.harness
            .drain_pre_domcontentloaded_content_security_policy_violation_tasks_for_test()
    }

    pub fn set_process_locale(&self, locale: Option<&str>) -> Result<(), FixtureError> {
        self.process_environment
            .set_locale(locale)
            .map_err(FixtureError::from_display)
    }

    pub fn set_process_timezone(&self, timezone: Option<&str>) -> Result<(), FixtureError> {
        self.process_environment
            .set_timezone(timezone)
            .map_err(FixtureError::from_display)
    }

    pub fn take_pending_location_navigation_url(&mut self) -> Option<String> {
        self.harness
            .take_pending_location_navigation_with_seed()
            .map(|navigation| navigation.url.to_string())
    }

    #[cfg(feature = "devtools")]
    pub fn press_dialog_escape(&mut self) -> Result<(), FixtureError> {
        for (event, key, code) in [
            ("keydown", "a", "KeyA"),
            ("keyup", "a", "KeyA"),
            ("keydown", "Escape", "Escape"),
            ("keyup", "Escape", "Escape"),
        ] {
            self.harness
                .dispatch_key_event(event, key, code, "", 0, false, false)
                .map_err(FixtureError::from_display)?;
        }
        Ok(())
    }

    pub fn materialize_single_child_default_realm(
        &mut self,
        message: &str,
    ) -> Result<(), FixtureError> {
        self.harness
            .materialize_single_child_default_realm_for_test_support(message)
            .map_err(FixtureError::from_display)
    }

    pub fn begin_local_storage_mutation_subscription(&mut self) {
        assert!(
            self.storage_mutation_subscription.is_none(),
            "renderer fixture already owns a storage mutation subscription"
        );
        self.storage_mutation_subscription = Some(
            self.harness
                .begin_local_storage_mutation_subscription_for_test_support(),
        );
    }

    pub fn finish_storage_mutation_subscription(&mut self) {
        self.storage_mutation_subscription
            .take()
            .expect("renderer fixture has no storage mutation subscription to finish");
    }

    pub fn close(self) -> Result<(), FixtureError> {
        let Self {
            harness,
            _resource_completions,
            storage_mutation_subscription,
            process_environment,
            js_runtime,
            document_isolate_lifetime,
        } = self;
        let pending_resource_requests = harness.pending_subresource_request_count();
        drop(harness);
        drop(_resource_completions);
        let has_unfinished_storage_subscription = storage_mutation_subscription.is_some();
        drop(storage_mutation_subscription);
        drop(process_environment);
        if pending_resource_requests != 0 {
            return Err(FixtureError(format!(
                "renderer fixture retained {pending_resource_requests} pending resource request(s)"
            )));
        }
        if has_unfinished_storage_subscription {
            return Err(FixtureError(
                "renderer fixture retained an unfinished storage mutation subscription".to_owned(),
            ));
        }
        if document_isolate_lifetime.upgrade().is_some() {
            return Err(FixtureError(
                "renderer fixture retained its document isolate".to_owned(),
            ));
        }
        drop(js_runtime);
        Ok(())
    }
}
