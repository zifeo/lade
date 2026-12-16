use serde_json::Value;

use super::super::agent::Agent;
use super::super::offer::{Plan, apply_plan};
use super::super::paths::{ItemVerb, hook_command, install_bin_from, project_hook_command};
use super::super::want::Want;
use super::super::write::{
    Scope, refresh_at, refresh_path, teardown_at, uninstall_plane, write_scoped,
};

#[test]
fn hook_command_never_writes_a_test_binary() {
    let command = hook_command(Agent::Codex);
    assert_eq!(command, "lade hook --harness codex");
}

#[test]
fn install_bin_from_drops_a_cargo_target() {
    assert_eq!(install_bin_from("/Users/me/lade/target/debug/lade"), "lade");
    assert_eq!(
        install_bin_from("/Users/me/lade/target/debug/deps/lade-abc"),
        "lade"
    );
    assert_eq!(
        install_bin_from("/usr/local/bin/lade"),
        "/usr/local/bin/lade"
    );
    assert_eq!(install_bin_from("lade"), "lade");
}

#[test]
fn project_hook_command_is_always_portable() {
    assert_eq!(
        project_hook_command(Agent::Cursor),
        "lade hook --harness cursor"
    );
}

#[test]
fn instantiate_does_not_double_an_absolute_bin() {
    let command = "/abs/target/debug/lade hook --harness claude";
    let out = Agent::Claude.instantiate(Scope::User, command);
    assert!(out.contains(command), "{out}");
    assert!(!out.contains("/abs/target/debug//abs/"), "{out}");
}

#[test]
fn refresh_at_repo_cwd_keeps_portable_project_hooks() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let home = tempfile::tempdir().unwrap();
    // Claude would write the copy of this repo's committed hook.
    refresh_at(home.path(), &root, &[Agent::Cursor, Agent::OpenCode]);
    let cursor = std::fs::read_to_string(root.join(".cursor/hooks.json")).unwrap();
    assert!(cursor.contains("lade hook --harness cursor"), "{cursor}");
    assert!(!cursor.contains("target/debug"), "{cursor}");
    let plugin = std::fs::read_to_string(root.join(".opencode/plugins/lade-pretool.js")).unwrap();
    assert!(
        plugin.contains(r#"process.env.LADE_BIN ?? "lade""#),
        "{plugin}"
    );
}

#[test]
fn refresh_updates_stale_hook_and_skips_missing() {
    let home = tempfile::tempdir().unwrap();
    let global = home.path().join(".codex").join("hooks.json");
    let other = home.path().join(".claude").join("settings.json");
    std::fs::create_dir_all(global.parent().unwrap()).unwrap();
    let stale = r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"lade hook"}]}]}}"#;
    std::fs::write(&global, stale).unwrap();
    let command = "/usr/local/bin/lade hook --harness codex";
    let want = Want::Command(command.to_string(), Scope::User);
    refresh_path(Agent::Codex, &global, &want);
    refresh_path(Agent::Claude, &other, &want);
    let updated = std::fs::read_to_string(&global).unwrap();
    assert!(
        Agent::Codex
            .hook_uses_command(Scope::User, &updated, command)
            .unwrap()
    );
    assert!(!other.exists());
}

#[test]
fn bundled_hooks_match_repo_files() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    assert_eq!(
        Agent::Cursor.snapshot(),
        std::fs::read_to_string(root.join(".cursor/hooks.json")).unwrap()
    );
    assert_eq!(
        Agent::Claude.snapshot(),
        std::fs::read_to_string(root.join(".claude/settings.json")).unwrap()
    );
    assert_eq!(
        Agent::Codex.snapshot(),
        std::fs::read_to_string(root.join(".codex/hooks.json")).unwrap()
    );
    assert_eq!(
        Agent::OpenCode.snapshot(),
        std::fs::read_to_string(root.join(".opencode/plugins/lade-pretool.js")).unwrap()
    );
}

#[test]
fn write_scoped_user_merges_claude_without_touching_other_keys() {
    let home = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    let path = home.path().join(".claude").join("settings.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        &path,
        r#"{"permissions":{"allow":["Bash"]},"model":"sonnet","hooks":{}}"#,
    )
    .unwrap();
    let line = write_scoped(Scope::User, "claude", home.path(), cwd.path(), true).unwrap();
    assert!(line.contains("installed"));
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(v["permissions"]["allow"][0], "Bash");
    assert_eq!(v["model"], "sonnet");
    assert!(
        Agent::Claude
            .has_hook(&std::fs::read_to_string(&path).unwrap())
            .unwrap()
    );
}

#[test]
fn uninstall_plane_removes_project_hook_only() {
    let home = tempfile::tempdir().unwrap();
    let dest = tempfile::tempdir().unwrap();
    apply_plan(
        &Plan {
            scope: Scope::Project,
            agents: vec![Agent::Cursor],
        },
        home.path(),
        dest.path(),
    )
    .unwrap();
    let report = uninstall_plane(Scope::Project, home.path(), dest.path()).unwrap();
    assert!(report.where_line.starts_with("this repo"));
    assert!(
        report
            .rows
            .iter()
            .any(|row| row.verb == ItemVerb::Removed && row.path == ".cursor/hooks.json")
    );
    assert!(
        !Agent::Cursor
            .has_hook(
                &std::fs::read_to_string(dest.path().join(".cursor").join("hooks.json")).unwrap()
            )
            .unwrap()
    );
}

#[test]
fn write_scoped_from_nested_cwd_updates_git_root() {
    let home = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir(repo.path().join(".git")).unwrap();
    let nested = repo.path().join("src").join("app");
    std::fs::create_dir_all(&nested).unwrap();
    write_scoped(Scope::Project, "cursor", home.path(), &nested, true).unwrap();
    let dest = repo.path().join(".cursor").join("hooks.json");
    let body = std::fs::read_to_string(&dest).unwrap();
    assert!(body.contains("lade hook --harness cursor"));
    assert!(!nested.join(".cursor").join("hooks.json").exists());
    write_scoped(Scope::Project, "cursor", home.path(), &nested, false).unwrap();
    let cleaned = std::fs::read_to_string(&dest).unwrap();
    assert!(!Agent::Cursor.has_hook(&cleaned).unwrap());
}

#[test]
fn write_scoped_from_nested_home_subdir_updates_git_root() {
    let home = tempfile::tempdir().unwrap();
    let repo = home.path().join("src").join("app");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::create_dir(repo.join(".git")).unwrap();
    let nested = repo.join("crate");
    std::fs::create_dir_all(&nested).unwrap();
    write_scoped(Scope::Project, "cursor", home.path(), &nested, true).unwrap();
    assert!(repo.join(".cursor").join("hooks.json").is_file());
    assert!(!nested.join(".cursor").join("hooks.json").exists());
}

#[test]
fn a_build_under_any_cargo_target_dir_is_not_pinned() {
    let build = tempfile::tempdir().unwrap();
    std::fs::write(build.path().join(".rustc_info.json"), "{}").unwrap();
    let bin = build.path().join("dist").join("lade");
    assert_eq!(install_bin_from(bin.to_str().unwrap()), "lade");
}

#[test]
fn write_scoped_enable_refuses_when_the_other_plane_exists() {
    let home = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir(repo.path().join(".git")).unwrap();
    write_scoped(Scope::User, "cursor", home.path(), repo.path(), true).unwrap();
    let err = write_scoped(Scope::Project, "cursor", home.path(), repo.path(), true).unwrap_err();
    assert!(
        err.to_string().contains("home and repo hooks both present"),
        "{err}"
    );
    assert!(!repo.path().join(".cursor").join("hooks.json").exists());
}

#[test]
fn enable_global_refuses_over_a_committed_claude_hook_without_its_copy() {
    let home = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir(repo.path().join(".git")).unwrap();
    std::fs::create_dir(repo.path().join(".claude")).unwrap();
    std::fs::write(
        repo.path().join(".claude").join("settings.json"),
        r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"lade hook --harness claude"}]}]}}"#,
    )
    .unwrap();
    let err = write_scoped(Scope::User, "claude", home.path(), repo.path(), true).unwrap_err();
    assert!(
        err.to_string().contains("home and repo hooks both present"),
        "{err}"
    );
    assert!(!home.path().join(".claude").join("settings.json").exists());
}

#[test]
fn a_config_that_is_not_utf8_fails_the_write_and_stays() {
    let home = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir(repo.path().join(".git")).unwrap();
    let path = repo.path().join(".cursor").join("hooks.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let bytes = b"{\"hooks\":{\"x\":\"\xff\"}}".to_vec();
    std::fs::write(&path, &bytes).unwrap();
    let err = write_scoped(Scope::Project, "cursor", home.path(), repo.path(), true).unwrap_err();
    assert!(err.to_string().contains("cannot read"), "{err}");
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

#[test]
fn a_config_that_is_not_utf8_fails_the_removal_and_stays() {
    let home = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir(repo.path().join(".git")).unwrap();
    let path = repo.path().join(".cursor").join("hooks.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let bytes = b"{\"hooks\":{\"x\":\"\xff\"}}".to_vec();
    std::fs::write(&path, &bytes).unwrap();
    let err = write_scoped(Scope::Project, "cursor", home.path(), repo.path(), false).unwrap_err();
    assert!(err.to_string().contains("cannot read"), "{err}");
    let err = teardown_at(home.path(), repo.path()).unwrap_err();
    assert!(err.to_string().contains("cannot read"), "{err}");
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

#[test]
fn an_unreadable_home_config_fails_the_repo_enable() {
    let home = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir(repo.path().join(".git")).unwrap();
    let home_config = home.path().join(".cursor").join("hooks.json");
    std::fs::create_dir_all(home_config.parent().unwrap()).unwrap();
    std::fs::write(&home_config, b"{\"x\":\"\xff\"}").unwrap();
    let err = write_scoped(Scope::Project, "cursor", home.path(), repo.path(), true).unwrap_err();
    assert!(err.to_string().contains("cannot read"), "{err}");
    assert!(!repo.path().join(".cursor").join("hooks.json").exists());
}

#[test]
fn write_scoped_project_without_git_is_skipped() {
    let home = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    let err = write_scoped(Scope::Project, "cursor", home.path(), cwd.path(), true).unwrap_err();
    assert!(err.to_string().contains("not a git repo"), "{err}");
    assert!(!cwd.path().join(".cursor").join("hooks.json").exists());
}

#[test]
fn write_scoped_claude_writes_settings_local_at_the_git_root() {
    let home = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir(repo.path().join(".git")).unwrap();
    let nested = repo.path().join("src");
    std::fs::create_dir_all(&nested).unwrap();
    write_scoped(Scope::Project, "claude", home.path(), &nested, true).unwrap();
    assert!(
        repo.path()
            .join(".claude")
            .join("settings.local.json")
            .is_file()
    );
    assert!(!repo.path().join(".claude").join("settings.json").exists());
    assert!(!nested.join(".claude").join("settings.json").exists());
}

#[test]
fn refresh_at_from_nested_cwd_updates_git_root() {
    let home = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir(repo.path().join(".git")).unwrap();
    let dest = repo.path().join(".cursor").join("hooks.json");
    std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
    std::fs::write(
        &dest,
        r#"{"version":1,"hooks":{"preToolUse":[{"command":"lade hook"}]}}"#,
    )
    .unwrap();
    let nested = repo.path().join("src");
    std::fs::create_dir_all(&nested).unwrap();
    refresh_at(home.path(), &nested, &[Agent::Cursor]);
    let updated = std::fs::read_to_string(&dest).unwrap();
    assert!(
        Agent::Cursor
            .hook_uses_command(Scope::Project, &updated, "lade hook --harness cursor")
            .unwrap()
    );
    assert!(!nested.join(".cursor").join("hooks.json").exists());
}

#[test]
fn teardown_at_from_nested_cwd_clears_git_root() {
    let home = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir(repo.path().join(".git")).unwrap();
    write_scoped(Scope::Project, "cursor", home.path(), repo.path(), true).unwrap();
    let dest = repo.path().join(".cursor").join("hooks.json");
    assert!(
        Agent::Cursor
            .has_hook(&std::fs::read_to_string(&dest).unwrap())
            .unwrap()
    );
    let nested = repo.path().join("src");
    std::fs::create_dir_all(&nested).unwrap();
    let report = teardown_at(home.path(), &nested).unwrap();
    assert!(
        report
            .rows
            .iter()
            .any(|row| row.verb == ItemVerb::Removed && row.path == ".cursor/hooks.json")
    );
    assert!(
        !Agent::Cursor
            .has_hook(&std::fs::read_to_string(&dest).unwrap())
            .unwrap()
    );
    assert!(!nested.join(".cursor").join("hooks.json").exists());
}

#[test]
fn write_scoped_project_and_uninstall_round_trip() {
    let home = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    std::fs::create_dir(cwd.path().join(".git")).unwrap();
    write_scoped(Scope::Project, "cursor", home.path(), cwd.path(), true).unwrap();
    let path = cwd.path().join(".cursor").join("hooks.json");
    let body = std::fs::read_to_string(&path).unwrap();
    assert!(body.contains("lade hook --harness cursor"));
    assert!(
        Agent::Cursor
            .hook_uses_command(Scope::Project, &body, "lade hook --harness cursor")
            .unwrap()
    );
    write_scoped(Scope::Project, "cursor", home.path(), cwd.path(), false).unwrap();
    let cleaned = std::fs::read_to_string(&path).unwrap();
    assert!(!Agent::Cursor.has_hook(&cleaned).unwrap());
}

#[test]
fn codex_user_path_honors_codex_home() {
    let home = tempfile::tempdir().unwrap();
    let alt = home.path().join("codex-account");
    temp_env::with_var("CODEX_HOME", Some(&alt), || {
        assert_eq!(
            Agent::Codex.config_path(home.path()),
            alt.join("hooks.json")
        );
    });
}

#[test]
fn a_test_never_reaches_the_codex_home_it_inherited() {
    let home = tempfile::tempdir().unwrap();
    let developer = tempfile::tempdir().unwrap();
    temp_env::with_var("CODEX_HOME", Some(developer.path()), || {
        assert_eq!(
            Agent::Codex.config_path(home.path()),
            home.path().join(".codex").join("hooks.json")
        );
    });
}
