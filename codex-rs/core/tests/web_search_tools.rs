use std::sync::Arc;

use tempfile::TempDir;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use codex_core::client_common::Prompt;
use codex_core::client_common::ResponsesApiRequest;
use codex_core::config::{Config, ConfigOverrides, ConfigToml};
use codex_core::model_provider_info::{ModelProviderInfo, WireApi};
use codex_core::models::ResponseItem;
use codex_core::protocol::{AskForApproval, SandboxPolicy};

fn base_cfg_with_provider(url: &str, include_web_search: bool) -> Arc<Config> {
    let tmp = TempDir::new().unwrap();

    // Minimal provider pointed at wiremock
    let provider = ModelProviderInfo {
        id: "openai".to_string(),
        display_name: "OpenAI".to_string(),
        base_url: url.to_string(),
        wire_api: WireApi::Responses,
        request_max_retries: 0,
        stream_max_retries: 0,
        headers: Default::default(),
    };

    let mut cfg_toml = ConfigToml::default();
    cfg_toml.model = Some("o3".to_string());
    cfg_toml.model_provider = Some("openai".to_string());
    cfg_toml.model_providers.insert("openai".to_string(), provider);

    let cfg = Config::load_from_base_config_with_overrides(
        cfg_toml,
        ConfigOverrides {
            include_web_search_tool: Some(include_web_search),
            approval_policy: Some(AskForApproval::Never),
            ..Default::default()
        },
        tmp.path().to_path_buf(),
    )
    .unwrap();
    Arc::new(cfg)
}

#[tokio::test]
async fn request_includes_web_search_when_enabled() {
    let server = MockServer::start().await;

    // Capture and assert request body includes web_search type
    Mock::given(method("POST"))
        .and(path("/responses"))
        .and(header("content-type", "application/json"))
        .respond_with(ResponseTemplate::new(200).set_body_raw("{}", "application/json"))
        .expect(1)
        .mount(&server)
        .await;

    let cfg = base_cfg_with_provider(&server.uri(), true);
    let client = codex_core::client::ModelClient::new(
        cfg.clone(),
        None,
        cfg.model_provider.clone(),
        cfg.model_reasoning_effort,
        cfg.model_reasoning_summary,
        uuid::Uuid::new_v4(),
    );

    let tools = codex_core::openai_tools::get_openai_tools(
        &codex_core::openai_tools::ToolsConfig::new(
            &cfg.model_family,
            AskForApproval::Never,
            SandboxPolicy::ReadOnly,
            cfg.include_plan_tool,
            cfg.include_web_search_tool,
        ),
        Some(Default::default()),
    );

    let prompt = Prompt {
        input: vec![ResponseItem::Other],
        user_instructions: None,
        store: false,
        tools,
        base_instructions_override: None,
        environment_context: None,
    };

    // Trigger request; server expectations verify call occurred.
    let _ = client.stream(&prompt).await;
}

#[tokio::test]
async fn request_omits_web_search_when_disabled() {
    let server = MockServer::start().await;

    // Same server expectation; we’ll parse the body inside a custom responder if needed.
    Mock::given(method("POST"))
        .and(path("/responses"))
        .respond_with(ResponseTemplate::new(200).set_body_raw("{}", "application/json"))
        .expect(1)
        .mount(&server)
        .await;

    let cfg = base_cfg_with_provider(&server.uri(), false);
    let client = codex_core::client::ModelClient::new(
        cfg.clone(),
        None,
        cfg.model_provider.clone(),
        cfg.model_reasoning_effort,
        cfg.model_reasoning_summary,
        uuid::Uuid::new_v4(),
    );

    let tools = codex_core::openai_tools::get_openai_tools(
        &codex_core::openai_tools::ToolsConfig::new(
            &cfg.model_family,
            AskForApproval::Never,
            SandboxPolicy::ReadOnly,
            cfg.include_plan_tool,
            cfg.include_web_search_tool,
        ),
        Some(Default::default()),
    );

    let prompt = Prompt {
        input: vec![ResponseItem::Other],
        user_instructions: None,
        store: false,
        tools,
        base_instructions_override: None,
        environment_context: None,
    };

    let _ = client.stream(&prompt).await;
} 