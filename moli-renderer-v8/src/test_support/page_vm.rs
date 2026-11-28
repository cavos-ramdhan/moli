use std::time::Instant;

use url::Url;

use super::FixtureError;
use crate::{
    JsRuntime, JsRuntimeOwner, PageId, RendererContentStripOptions, RendererMarkdownOptions,
    dom::native::DomHost,
    local_executor::JsLocalExecutor,
    network::{ResourceRequestClient, ResourceRequestClientOwner},
    runtime::{
        PageVm, PageVmEnvConfig, PageVmRuntimeHooks, RendererBrowserContextRuntime,
        RendererBrowserContextRuntimeOwner,
    },
};

/// Opaque PageVm boundary for migrated rendering behavior tests.
pub struct PageVmFixture {
    page_vm: PageVm,
    _request_client_owner: ResourceRequestClientOwner,
    _browser_context_owner: RendererBrowserContextRuntimeOwner,
    js_runtime: JsRuntimeOwner,
    document_isolate_lifetime: std::sync::Weak<()>,
}

impl PageVmFixture {
    pub fn new_html_at(url: &str, markup: &str) -> Result<Self, FixtureError> {
        let document_url = Url::parse(url).map_err(FixtureError::from_display)?;
        let dom_host = DomHost::from_dom(
            moli_parser::HtmlParser::SCRIPTING_ENABLED.parse(document_url, markup.to_owned()),
        );
        let js_runtime = JsRuntime::initialize();
        let request_client_owner =
            ResourceRequestClient::new(&Default::default()).map_err(FixtureError::from_display)?;
        let browser_context_owner = RendererBrowserContextRuntime::new();
        let runtime_hooks =
            PageVmRuntimeHooks::standalone_for_test_support(browser_context_owner.handle());
        let page_vm = PageVm::new(
            PageId::new_for_testing(1),
            JsLocalExecutor::new(),
            &request_client_owner,
            &PageVmEnvConfig {
                window_identity: Default::default(),
                web_storage: crate::RendererWebStorageHandles::ephemeral(),
                root_frame_id: None,
                main_document_commit: None,
                top_level_storage_key: None,
                document_start_scripts: Vec::new(),
                runtime_bindings: Vec::new(),
                runtime_inspector_session_restore_snapshots: Vec::new(),
                runtime_isolated_worlds: Vec::new(),
                permission_overrides: Vec::new(),
                extra_http_headers: Default::default(),
                navigator_identity: request_client_owner.browser_identity().clone(),
                document_policy_container: Default::default(),
                document_default_language: None,
                document_last_modified: None,
                document_settings: Default::default(),
                network_offline: false,
                blocked_url_patterns: Vec::new(),
                indexed_db_manager: None,
                storage_bucket_store: None,
                fetch_subresource_interception_classes:
                    crate::types::SubresourceInterceptionClasses::NONE,
                layout_configuration: moli_page_types::LayoutConfiguration {
                    policy: crate::real_layout_test_policy(),
                    scrollbars_hidden: false,
                    ..Default::default()
                },
                wpt_extensions_enabled: false,
                navigation_bootstrap_entry: None,
                reserved_service_worker_client_id: None,
            },
            runtime_hooks,
            dom_host,
            Instant::now(),
        )
        .map_err(FixtureError::from_display)?;
        let document_isolate_lifetime = page_vm.document_isolate_lifetime_probe_for_test_support();
        Ok(Self {
            page_vm,
            _request_client_owner: request_client_owner,
            _browser_context_owner: browser_context_owner,
            js_runtime,
            document_isolate_lifetime,
        })
    }

    pub fn eval_json(&mut self, source: &str) -> Result<String, FixtureError> {
        self.page_vm
            .eval_json_for_test_support(source)
            .map_err(FixtureError::from_display)
    }

    pub fn render_markdown(&self, strip_css: bool) -> Result<String, FixtureError> {
        Ok(self.page_vm.render_markdown(RendererMarkdownOptions {
            strip: RendererContentStripOptions {
                css: strip_css,
                ..Default::default()
            },
        }))
    }

    pub fn close(self) -> Result<(), FixtureError> {
        let Self {
            page_vm,
            _request_client_owner,
            _browser_context_owner,
            js_runtime,
            document_isolate_lifetime,
        } = self;
        let pending_resource_requests = page_vm.pending_resource_requests_for_test_support();
        drop(page_vm);
        drop(_request_client_owner);
        drop(_browser_context_owner);
        if pending_resource_requests != 0 {
            return Err(FixtureError(format!(
                "renderer fixture retained {pending_resource_requests} pending resource request(s)"
            )));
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
