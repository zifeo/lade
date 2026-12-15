use super::super::bin::{invoked_lade_bin_from, lade_on_path};
use super::super::handle;
use super::{
    assert_wraps_with_ticket, test_config, test_config_with_disclaimer, with_cursor_env,
    with_ticket_tmpdir,
};
use crate::config::{Audience, LadeFile};
use serde_json::json;
use std::ffi::OsString;
use std::path::PathBuf;
use tempfile::tempdir;

#[test]
fn test_match_wraps_cursor() {
    with_cursor_env(|| {
        with_ticket_tmpdir(|| {
            let (config, _dir) = test_config("^echo");
            let input = r#"{"tool_input": {"command": "echo hello"}}"#;
            let result = handle(&config, input, Audience::Agent, None).unwrap();
            assert_wraps_with_ticket(&result, "echo hello");
            assert!(result.contains("updated_input"));
            assert!(!result.contains("LADE_VIA=pretool "));
        });
    });
}

#[test]
fn test_match_wraps_claude() {
    temp_env::with_vars(
        [
            ("CURSOR_VERSION", None),
            ("CLAUDE_PROJECT_DIR", Some("/tmp")),
            ("CODEX_THREAD_ID", None),
            ("OPENCODE", None),
        ],
        || {
            with_ticket_tmpdir(|| {
                let (config, _dir) = test_config("^echo");
                let input = r#"{"tool_input": {"command": "echo hello"}}"#;
                let result = handle(&config, input, Audience::Agent, None).unwrap();
                assert_wraps_with_ticket(&result, "echo hello");
                assert!(result.contains("hookSpecificOutput"));
                assert!(result.contains("updatedInput"));
                assert!(!result.contains("LADE_VIA=pretool "));
            });
        },
    );
}

#[test]
fn test_match_wraps_codex() {
    temp_env::with_vars(
        [
            ("CURSOR_VERSION", None),
            ("CLAUDE_PROJECT_DIR", None),
            ("CODEX_THREAD_ID", Some("thr_1")),
            ("OPENCODE", None),
        ],
        || {
            with_ticket_tmpdir(|| {
                let (config, _dir) = test_config("^echo");
                let input = r#"{"tool_name":"Bash","tool_input":{"command":"echo hello"},"hook_event_name":"PreToolUse"}"#;
                let result = handle(&config, input, Audience::Agent, None).unwrap();
                assert_wraps_with_ticket(&result, "echo hello");
                assert!(result.contains("updatedInput"));
                assert!(!result.contains("LADE_VIA=pretool "));
            });
        },
    );
}

#[test]
fn a_claude_or_codex_rewrite_names_the_wrap_to_the_reviewer() {
    for (harness, event) in [("claude", "PreToolUse"), ("codex", "PreToolUse")] {
        with_ticket_tmpdir(|| {
            let (config, _dir) = test_config("^echo");
            let input = format!(
                r#"{{"hook_event_name":"{event}","tool_name":"Bash","tool_input":{{"command":"echo hello"}}}}"#
            );
            let result = handle(&config, &input, Audience::Agent, Some(harness)).unwrap();
            let reply: serde_json::Value = serde_json::from_str(&result).unwrap();
            let hook_output = reply["hookSpecificOutput"].as_object().unwrap();
            assert_eq!(hook_output["permissionDecision"], "allow", "{result}");
            let reason = hook_output["permissionDecisionReason"]
                .as_str()
                .unwrap_or_default();
            assert!(reason.contains("Lade"), "{harness}: {reason}");
            assert!(reason.contains("lade"), "{harness}: {reason}");
            let context = hook_output["additionalContext"]
                .as_str()
                .unwrap_or_default();
            assert!(context.contains("Lade"), "{harness}: {context}");
        });
    }
}

#[test]
fn a_peeled_vehicle_rewrite_carries_no_wrap_words() {
    for harness in ["claude", "codex"] {
        with_ticket_tmpdir(|| {
            let dir = tempdir().unwrap();
            std::fs::write(
                dir.path().join("lade.yml"),
                "\"^echo\":\n  \".\":\n    log: true\n",
            )
            .unwrap();
            let config = LadeFile::build(dir.path().to_path_buf()).unwrap();
            let input = r#"{"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"lade inject -- echo hello"}}"#;
            let result = handle(&config, input, Audience::Agent, Some(harness)).unwrap();
            assert!(result.contains("\"updatedInput\""), "{harness}: {result}");
            assert!(
                result.contains("\"command\":\"echo hello\""),
                "{harness}: {result}"
            );
            assert!(
                !result.contains("permissionDecisionReason"),
                "{harness}: {result}"
            );
            assert!(!result.contains("additionalContext"), "{harness}: {result}");
        });
    }
}

#[test]
fn a_cursor_or_opencode_rewrite_carries_no_claude_fields() {
    with_cursor_env(|| {
        with_ticket_tmpdir(|| {
            let (config, _dir) = test_config("^echo");
            let cursor = r#"{"hook_event_name":"preToolUse","tool_name":"Shell","tool_input":{"command":"echo hello"}}"#;
            let result = handle(&config, cursor, Audience::Agent, Some("cursor")).unwrap();
            assert!(result.contains("updated_input"), "{result}");
            assert!(!result.contains("permissionDecisionReason"), "{result}");
            assert!(!result.contains("additionalContext"), "{result}");
        });
    });
    with_ticket_tmpdir(|| {
        let (config, _dir) = test_config("^echo");
        let opencode = r#"{"hook_source":"opencode-plugin","command":"echo hello"}"#;
        let result = handle(&config, opencode, Audience::Agent, Some("opencode")).unwrap();
        assert!(result.contains("--pretool"), "{result}");
        assert!(!result.contains("permissionDecisionReason"), "{result}");
        assert!(!result.contains("additionalContext"), "{result}");
    });
}

#[test]
fn test_log_only_dot_does_not_wrap() {
    with_cursor_env(|| {
        with_ticket_tmpdir(|| {
            let dir = tempdir().unwrap();
            std::fs::write(dir.path().join("lade.yml"), ".:\n  .:\n    log: true\n").unwrap();
            let config = LadeFile::build(dir.path().to_path_buf()).unwrap();
            let input = r#"{"tool_input": {"command": "gcloud auth list"}}"#;
            let result = handle(&config, input, Audience::Agent, None).unwrap();
            assert!(result.contains("allow"));
            assert!(!result.contains("updated_input"));
            assert!(!result.contains("--pretool"));
            let tickets = std::env::var("LADE_TICKET_DIR").unwrap();
            assert!(
                std::fs::read_dir(&tickets).unwrap().next().is_none(),
                "log-only match must not write a ticket"
            );
        });
    });
}

#[test]
fn test_disclaimer_only_is_rewritten() {
    with_cursor_env(|| {
        with_ticket_tmpdir(|| {
            let dir = tempdir().unwrap();
            std::fs::write(
                dir.path().join("lade.yml"),
                "\"^echo\":\n  \".\":\n    disclaimer: \"Danger ahead.\"\n",
            )
            .unwrap();
            let config = LadeFile::build(dir.path().to_path_buf()).unwrap();
            let input = r#"{"tool_input": {"command": "echo hello"}}"#;
            let result = handle(&config, input, Audience::Agent, None).unwrap();
            assert_wraps_with_ticket(&result, "echo hello");
        });
    });
}

#[test]
fn test_pin_only_is_rewritten() {
    with_cursor_env(|| {
        with_ticket_tmpdir(|| {
            let dir = tempdir().unwrap();
            std::fs::write(
                dir.path().join("lade.yml"),
                "\"^jq\":\n  jq: \"core:jq@1.7.1\"\n",
            )
            .unwrap();
            let config = LadeFile::build(dir.path().to_path_buf()).unwrap();
            let input = r#"{"tool_input": {"command": "jq --version"}}"#;
            let result = handle(&config, input, Audience::Agent, None).unwrap();
            assert_wraps_with_ticket(&result, "jq --version");
        });
    });
}

#[test]
fn a_setup_package_on_a_command_rule_goes_to_the_wrap() {
    with_cursor_env(|| {
        with_ticket_tmpdir(|| {
            let dir = tempdir().unwrap();
            std::fs::write(
                dir.path().join("lade.yml"),
                "\"^git\":\n  x: apm://github/owner/pkg\n",
            )
            .unwrap();
            let config = LadeFile::build(dir.path().to_path_buf()).unwrap();
            let input = r#"{"tool_input": {"command": "git status"}}"#;
            let result = handle(&config, input, Audience::Agent, None).unwrap();
            assert!(result.contains("updated_input"), "{result}");
            assert!(result.contains("--pretool -- 'git status'"), "{result}");
        });
    });
}

#[test]
fn test_claude_no_match_allows_silently() {
    temp_env::with_vars(
        [
            ("CURSOR_VERSION", None),
            ("CLAUDE_PROJECT_DIR", Some("/tmp")),
            ("CODEX_THREAD_ID", None),
            ("OPENCODE", None),
        ],
        || {
            let (config, _dir) = test_config("^terraform");
            let input = r#"{"tool_input":{"command":"echo hello"},"hook_event_name":"PreToolUse"}"#;
            let result = handle(&config, input, Audience::Agent, None).unwrap();
            assert_eq!(result, "");
        },
    );
}

// Disclaimer enforcement lives in `lade inject` (prints it to stderr, then
// fails closed), so the hook rewrites a disclaimer-carrying command like any
// other match. See `prompt::resolve_disclaimers`.
#[test]
fn test_disclaimer_command_is_rewritten() {
    temp_env::with_vars(
        [
            ("CURSOR_VERSION", Some("1.0")),
            ("CLAUDE_PROJECT_DIR", None),
            ("CODEX_THREAD_ID", None),
            ("CODEX_SANDBOX", None),
            ("CODEX_HOME", None),
            ("OPENCODE", None),
            ("LADE_APPROVE", None),
        ],
        || {
            with_ticket_tmpdir(|| {
                let (config, _dir) = test_config_with_disclaimer("^echo", "Danger ahead.");
                let input = r#"{"tool_input": {"command": "echo hello"}}"#;
                let result = handle(&config, input, Audience::Agent, None).unwrap();
                assert_wraps_with_ticket(&result, "echo hello");
                assert!(result.contains("updated_input"));
                assert!(!result.contains("LADE_VIA=pretool "));
                assert!(!result.contains("deny"));
            });
        },
    );
}

#[test]
fn test_env_prefix_kept_before_inject() {
    with_cursor_env(|| {
        with_ticket_tmpdir(|| {
            let (config, _dir) = test_config("^echo");
            let input = r#"{"tool_input": {"command": "LADE_APPROVE=ab12c echo hello"}}"#;
            let result = handle(&config, input, Audience::Agent, None).unwrap();
            assert!(result.contains("LADE_APPROVE=ab12c "));
            assert_wraps_with_ticket(&result, "echo hello");
            assert!(!result.contains("LADE_VIA=pretool "));
        });
    });
}

#[test]
fn an_assignment_with_spaces_stays_inside_the_wrap() {
    with_cursor_env(|| {
        with_ticket_tmpdir(|| {
            let (config, _dir) = test_config(".");
            for command in [
                "d=$(getconf DARWIN_USER_CACHE_DIR)x; echo \"$d\"",
                "MSG=\"a b\" echo \"$MSG\"",
                "T=`date +%s` echo $T",
                "T=/tmp/x && echo $T",
                "T=/tmp/x || echo $T",
                "A=1 T=/tmp/x\necho $T",
            ] {
                let input = json!({"tool_input": {"command": command}}).to_string();
                let result = handle(&config, &input, Audience::Agent, None).unwrap();
                let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
                let rewritten = parsed["updated_input"]["command"].as_str().unwrap();
                let quoted = format!("'{}' && true", command.replace('\'', "'\\''"));
                assert!(rewritten.ends_with(&quoted), "{rewritten}");
                assert!(!rewritten.starts_with(&command[..2]), "{rewritten}");
            }
        });
    });
}

#[test]
fn test_writes_raw_agent_on_ticket() {
    with_cursor_env(|| {
        with_ticket_tmpdir(|| {
            let (config, _dir) = test_config("^echo");
            let input = r#"{"tool_name":"Shell","tool_input":{"command":"echo hello"},"hook_event_name":"preToolUse","conversation_id":"conv_1","model_id":"grok"}"#;
            let result = handle(&config, input, Audience::Agent, Some("cursor")).unwrap();
            let after_flag = result
                .split("--pretool")
                .nth(1)
                .expect("result should contain --pretool");
            let token = after_flag
                .strip_prefix('=')
                .unwrap_or(after_flag)
                .split_whitespace()
                .next()
                .expect("token after --pretool");
            let pre: serde_json::Value =
                serde_json::from_slice(&std::fs::read(crate::ticket::path(token)).unwrap())
                    .unwrap();
            assert_eq!(pre["agent"]["harness"], "cursor");
            assert_eq!(pre["agent"]["session"], "conv_1");
            assert_eq!(pre["agent"]["model"], "grok");
        });
    });
}

#[test]
fn test_cursor_version_does_not_override_codex_envelope() {
    temp_env::with_vars(
        [
            ("CURSOR_VERSION", Some("1.0")),
            ("CLAUDE_PROJECT_DIR", None),
            ("CODEX_THREAD_ID", Some("thr_1")),
            ("OPENCODE", None),
        ],
        || {
            with_ticket_tmpdir(|| {
                let (config, _dir) = test_config("^echo");
                let input = r#"{"tool_name":"Bash","tool_input":{"command":"echo hello"},"hook_event_name":"PreToolUse","turn_id":"t1"}"#;
                let result = handle(&config, input, Audience::Agent, None).unwrap();
                assert!(result.contains("updatedInput"));
                assert!(!result.contains("updated_input"));
                assert_wraps_with_ticket(&result, "echo hello");
            });
        },
    );
}

#[test]
fn test_pretool_use_event_keeps_claude_envelope_with_cursor_version() {
    with_cursor_env(|| {
        let (config, _dir) = test_config("^echo");
        let input = r#"{"tool_name":"Bash","tool_input":{"command":"echo hello"},"hook_event_name":"PreToolUse"}"#;
        let result = handle(&config, input, Audience::Agent, None).unwrap();
        assert!(result.contains("updatedInput"));
        assert!(!result.contains("updated_input"));
    });
}

#[test]
fn test_rewrite_has_ticket_id_between_flag_and_command() {
    with_cursor_env(|| {
        with_ticket_tmpdir(|| {
            let (config, _dir) = test_config("^echo");
            let input = r#"{"tool_input": {"command": "echo hello"}}"#;
            let result = handle(&config, input, Audience::Agent, None).unwrap();
            let after_flag = result
                .split("--pretool")
                .nth(1)
                .expect("result should contain --pretool");
            let rest = after_flag.trim_start_matches('=').trim_start();
            let id = rest
                .split_whitespace()
                .next()
                .expect("ticket id after --pretool");
            assert!(crate::ticket::is_id(id));
            assert!(
                rest[id.len()..].trim_start().starts_with("'echo hello'"),
                "quoted command should follow ticket id, got: {rest}"
            );
        });
    });
}

#[test]
fn unread_json_allows_and_stays_open() {
    let (config, _dir) = test_config("^echo");
    let result = handle(&config, "not json at all", Audience::Agent, Some("claude")).unwrap();
    assert_eq!(result, "");
}

#[test]
fn unread_pretool_without_command_allows_and_stays_open() {
    let (config, _dir) = test_config("^echo");
    let result = handle(
        &config,
        r#"{"tool_name":"Bash","hook_event_name":"PreToolUse"}"#,
        Audience::Agent,
        Some("claude"),
    )
    .unwrap();
    assert_eq!(result, "");
}

#[test]
fn a_rewrite_names_bare_lade_whichever_binary_ran_the_hook() {
    with_cursor_env(|| {
        with_ticket_tmpdir(|| {
            temp_env::with_var("PATH", Some("/no/such/lade-path"), || {
                let (config, _dir) = test_config("^echo");
                let input = r#"{"tool_input": {"command": "echo hello"}}"#;
                let result = handle(&config, input, Audience::Agent, None).unwrap();
                let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
                let command = parsed["updated_input"]["command"].as_str().unwrap();
                assert!(command.starts_with("lade --pretool="), "{command}");
            });
        });
    });
}

#[test]
fn invoked_lade_bin_from_path_stays_bare() {
    let exe = PathBuf::from("/opt/lade");
    assert_eq!(
        invoked_lade_bin_from(Some(OsString::from("lade")), Some(exe.clone()), false),
        "lade"
    );
    assert_eq!(
        invoked_lade_bin_from(Some(OsString::from("lade.exe")), Some(exe.clone()), false),
        "lade.exe"
    );
    assert_eq!(
        invoked_lade_bin_from(
            Some(OsString::from("/opt/custom/lade")),
            Some(exe.clone()),
            false
        ),
        "/opt/lade"
    );
    assert_eq!(
        invoked_lade_bin_from(
            Some(OsString::from("./target/debug/lade")),
            Some(exe),
            false
        ),
        "/opt/lade"
    );
}

#[test]
fn invoked_lade_bin_from_path_falls_back_when_on_path() {
    let exe = PathBuf::from("/Users/me/.cargo/bin/lade");
    assert_eq!(
        invoked_lade_bin_from(
            Some(OsString::from("/Users/me/.cargo/bin/lade")),
            Some(exe.clone()),
            true
        ),
        "lade"
    );
    assert_eq!(
        invoked_lade_bin_from(Some(OsString::from("./target/debug/lade")), Some(exe), true),
        "lade"
    );
}

#[test]
fn lade_on_path_sees_a_file() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lade"), b"").unwrap();
    temp_env::with_var("PATH", Some(dir.path()), || {
        assert!(lade_on_path());
    });
    temp_env::with_var("PATH", Some("/no/such/lade-path"), || {
        assert!(!lade_on_path());
    });
}

#[test]
fn rewrite_keeps_other_tool_input_fields() {
    with_ticket_tmpdir(|| {
        let (config, dir) = test_config("^echo");
        let workdir = dir.path().to_string_lossy().into_owned();
        let cursor = json!({
            "hook_event_name": "preToolUse",
            "tool_input": {"command": "echo hello", "working_directory": workdir},
        });
        let claude = json!({
            "hook_event_name": "PreToolUse",
            "tool_name": "Bash",
            "tool_input": {"command": "echo hello", "description": "say hi", "timeout": 5000},
        });
        let codex = json!({
            "hook_event_name": "PreToolUse",
            "turn_id": "t1",
            "tool_input": {"command": "echo hello", "workdir": workdir},
        });
        for (harness, input, envelope) in [
            ("cursor", cursor, "/updated_input"),
            ("claude", claude, "/hookSpecificOutput/updatedInput"),
            ("codex", codex, "/hookSpecificOutput/updatedInput"),
        ] {
            let result =
                handle(&config, &input.to_string(), Audience::Agent, Some(harness)).unwrap();
            let reply: serde_json::Value = serde_json::from_str(&result).unwrap();
            let updated = reply
                .pointer(envelope)
                .unwrap_or_else(|| panic!("{result}"));
            let mut expected = input["tool_input"].clone();
            let command = updated["command"].as_str().unwrap();
            assert!(command.contains("--pretool"), "{harness}: {command}");
            expected["command"] = json!(command);
            assert_eq!(updated, &expected, "{harness}");
        }
    });
}

#[test]
fn a_rule_lade_cannot_plan_still_wraps_the_line() {
    with_cursor_env(|| {
        with_ticket_tmpdir(|| {
            let dir = tempdir().unwrap();
            std::fs::write(dir.path().join("lade.yml"), "\"^echo\":\n  DB-PASS: x\n").unwrap();
            let config = LadeFile::build(dir.path().to_path_buf()).unwrap();
            let input = r#"{"tool_input": {"command": "echo hello"}}"#;
            let result = handle(&config, input, Audience::Agent, None).unwrap();
            assert!(result.contains("--pretool -- 'echo hello'"), "{result}");
        });
    });
}
