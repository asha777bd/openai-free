## Goal
Integrate OpenAI Responses `web_search` as a first‑class tool in Codex, mirroring existing tool plumbing (schema → inclusion → request serialization) while avoiding local backend handling (the provider executes it). Provide a config flag to gate inclusion, basic tests, and docs.

## Scope
- Add a new built‑in tool variant for `web_search` in the tools layer.
- Gate inclusion behind configuration and wire through TUI defaults.
- Ensure the tool appears in the Responses API `tools` array as `{ "type": "web_search" }` when enabled.
- No server‑side function call handler is required (provider‑handled).

## Non‑Goals
- Custom UI rendering of search activity/results.
- Chat Completions support (optional later; Responses is primary per requirements).
- Custom MCP wrapper for search.

## Design summary
- Extend `OpenAiTool` (currently supports `function` and `local_shell`) to include a `web_search` variant serialized as `{ "type": "web_search" }`.
- Add `include_web_search_tool` to config, propagate into `ToolsConfig`, and include it alongside existing tools in `get_openai_tools(..)` only when using the Responses wire API.
- Requests: existing serialization (`create_tools_json_for_responses_api`) already uses serde on `OpenAiTool`; adding a new enum variant will serialize correctly.
- Backend routing: no changes; `web_search` is executed by OpenAI, not locally.

## File-by-file edits
- core/src/openai_tools.rs
  - Add new enum variant `WebSearch` to `OpenAiTool` with serde rename `"web_search"`.
  - Ensure unit tests that assert tool names/types are updated or extended to include `web_search` when enabled.
  - Optionally add a helper `create_web_search_tool() -> OpenAiTool` returning `OpenAiTool::WebSearch`.

- core/src/config.rs
  - `Config`: add `include_web_search_tool: bool` (default false).
  - `ConfigOverrides`: add `include_web_search_tool: Option<bool>`.
  - Thread the override into the final `Config` value similar to `include_plan_tool`.
  - If `ConfigToml` type exists in this file (it does), add optional TOML fields to support persistent configuration (e.g., `include_web_search_tool` under profiles and/or root).

- core/src/openai_tools.rs (ToolsConfig)
  - Extend `ToolsConfig` with `web_search_tool: bool`.
  - Extend `ToolsConfig::new(..)` signature to accept `include_web_search_tool: bool` and set the field.
  - In `get_openai_tools(..)`, append `OpenAiTool::WebSearch` when `config.web_search_tool` is true AND the provider wire API is Responses. If provider context is not available here, defer the guard to call‑sites (see next item).

- core/src/codex.rs
  - When constructing `ToolsConfig::new(..)`, pass `config.include_web_search_tool`.
  - Optionally gate by provider wire API if easily accessible at this point; otherwise, rely on downstream checks or keep unconditional (provider will ignore unsupported tool types, but prefer guarding to avoid 4xx).

- core/src/client.rs
  - No functional change beyond ensuring `create_tools_json_for_responses_api` includes `{ "type": "web_search" }` when present.

- tui/src/lib.rs
  - Consider defaulting `include_web_search_tool: Some(true)` for the TUI, similar to how `include_plan_tool` is forced on. If you prefer opt‑in, skip this and rely on config.

- mcp-server/src/codex_tool_config.rs (optional)
  - Add an `include-web-search-tool` boolean for parity with plan tool toggles. Wire through to the session’s `ToolsConfig` the same way others are threaded.

## Tests
- core/src/openai_tools.rs
  - Add/extend unit tests to verify:
    - When `web_search_tool: true`, `get_openai_tools(..)` contains a `web_search` entry.
    - When false, it does not.
  - If tests currently assert exact tool names, update them to be resilient or add new dedicated tests for web search.

## Docs
- config.md
  - Document `include_web_search_tool` with a short description: “Include OpenAI’s built‑in web search tool in the tools list for Responses API models.”
  - Add example: `-c include_web_search_tool=true` or TOML snippet.

## Acceptance criteria
- Enabling the flag produces a request payload that includes `{"type":"web_search"}` in the `tools` array for Responses API requests.
- No changes are required to `handle_function_call`; web search runs server‑side by OpenAI.
- Existing features (shell, plan, MCP) remain unaffected.
- Unit tests covering tool inclusion pass.

## Risks and mitigations
- Provider/model incompatibility: Some models/providers may not support `web_search`.
  - Mitigation: Only enable for providers using the Responses API (guard by `WireApi::Responses`), and keep default disabled.
- Serialization drift: Adding a new enum variant must preserve existing JSON for other variants.
  - Mitigation: Add tests that snapshot/compare JSON for existing variants.

## Rollout
- Phase 1: Land behind `include_web_search_tool=false` default; unit tests only.
- Phase 2: Opt‑in via TUI or CLI/config for dogfooding.
- Phase 3: Consider turning on by default in TUI if stable.

## Follow-ups (out of scope for this PR)
- UI signals for web search activity (e.g., dedicated event or badge).
- Chat Completions parity (represent `web_search` differently or omit when not supported).
- Safety and policy prompts to guide when to use search. 

## Default and CLI flag
- Default: `include_web_search_tool` is OFF by default.
- CLI enablement: add `--search` flag (TUI and/or CLI) that sets `include_web_search_tool=true` via `ConfigOverrides` for the session.
- Example usage: `codex tui --search` (or equivalent front‑end) to enable the tool without editing config files. 