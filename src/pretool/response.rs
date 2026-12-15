use super::platform::Platform;
use serde_json::{Value, json};

/// Wrap the Claude-compatible `hookSpecificOutput` envelope around `fields`.
/// Codex uses this same PreToolUse rewrite contract.
fn hook_specific(fields: Value) -> String {
    let mut out = json!({ "hookEventName": "PreToolUse" });
    if let (Some(obj), Some(extra)) = (out.as_object_mut(), fields.as_object()) {
        obj.extend(extra.iter().map(|(k, v)| (k.clone(), v.clone())));
    }
    json!({ "hookSpecificOutput": out }).to_string()
}

pub(super) fn format_allow(platform: &Platform) -> String {
    match platform {
        Platform::Cursor => json!({"permission": "allow"}).to_string(),
        Platform::ClaudeCode | Platform::Codex | Platform::OpenCode => String::new(),
    }
}

pub(super) fn format_allow_verb(platform: &Platform) -> String {
    match platform {
        Platform::Cursor => json!({"permission": "allow"}).to_string(),
        Platform::ClaudeCode | Platform::Codex | Platform::OpenCode => "{}".to_string(),
    }
}

/// A wrap hides the command behind `lade … && true`, and the harness
/// reviews and prompts on that line, not the one Claude or the model wrote:
/// "Allow `lade`, `true`?" says nothing about what runs. Both fields are
/// documented for these two harnesses; the other envelopes have no place
/// for them. A rewrite that only peels a Lade vehicle back to its inner
/// command starts no wrap and says nothing about one.
const WRAP_REASON: &str = "Lade wraps this command for the access its lade.yml binds. The line after `lade` runs \
     unchanged; `&& true` only keeps the harness shell as Lade's parent and its exit status.";
const WRAP_CONTEXT: &str =
    "Lade wrapped this command for its secrets, tunnels and pins; run it as shown.";

/// `wrapped`: the new line is a Lade wrap, not a peeled vehicle.
pub(super) fn format_modify(
    platform: &Platform,
    tool_input: &Value,
    new_command: &str,
    wrapped: bool,
) -> String {
    // § j0my6hfhx.c@mdnnr
    let mut updated = tool_input.clone();
    updated["command"] = json!(new_command);

    match platform {
        // § one j0my6hfhx.e@28xky
        Platform::ClaudeCode | Platform::Codex if wrapped => hook_specific(json!({
            "permissionDecision": "allow",
            "updatedInput": updated,
            "permissionDecisionReason": WRAP_REASON,
            "additionalContext": WRAP_CONTEXT,
        })),
        Platform::ClaudeCode | Platform::Codex => hook_specific(json!({
            "permissionDecision": "allow",
            "updatedInput": updated
        })),
        Platform::OpenCode => json!({ "command": new_command }).to_string(),
        Platform::Cursor => json!({
            "permission": "allow",
            "updated_input": updated
        })
        .to_string(),
    }
}

pub(super) fn allow(platform: Option<Platform>) -> String {
    // § f7eb9ymg0.b@1835d
    match platform {
        Some(platform) => format_allow(&platform),
        None => String::new(),
    }
}

pub(super) fn allow_verb(platform: Option<Platform>) -> String {
    // § f7eb9ymg0.b@qheyw
    match platform {
        Some(platform) => format_allow_verb(&platform),
        None => "{}".to_string(),
    }
}

pub(super) fn modify(platform: Option<Platform>, tool_input: &Value, new_command: &str) -> String {
    // § f7eb9ymg0.b@atn35
    match platform {
        Some(platform) => format_modify(&platform, tool_input, new_command, true),
        None => format_modify(&Platform::ClaudeCode, tool_input, new_command, true),
    }
}

/// The rewrite of a peeled Lade vehicle: the inner line runs bare, so no
/// wrap words belong in the answer.
pub(super) fn modify_unwrapped(
    platform: Option<Platform>,
    tool_input: &Value,
    new_command: &str,
) -> String {
    match platform {
        Some(platform) => format_modify(&platform, tool_input, new_command, false),
        None => format_modify(&Platform::ClaudeCode, tool_input, new_command, false),
    }
}

/// OpenCode's plugin answers only with a command, so it gets `failing`, a
/// line that refuses itself.
pub(super) fn deny(
    platform: Option<Platform>,
    tool_input: &Value,
    failing: &str,
    reason: &str,
) -> String {
    // § j0my6hfhx.d@qvb38
    match platform.unwrap_or(Platform::ClaudeCode) {
        Platform::ClaudeCode | Platform::Codex => hook_specific(json!({
            "permissionDecision": "deny",
            "permissionDecisionReason": reason
        })),
        Platform::Cursor => json!({
            "permission": "deny",
            "user_message": reason,
            "agent_message": reason
        })
        .to_string(),
        Platform::OpenCode => format_modify(&Platform::OpenCode, tool_input, failing, false),
    }
}
