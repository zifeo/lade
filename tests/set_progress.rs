mod common;
use predicates::prelude::PredicateBooleanExt;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_set_overlay_shows_overridden_progress() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    fs::write(
        dir.path().join("lade.yml"),
        ".:\n  TOKEN: a\n\"echo\":\n  TOKEN: b\n",
    )
    .unwrap();
    common::lade(home.path())
        .current_dir(dir.path())
        .args(["set", "echo hi"])
        .assert()
        .success()
        .stdout(predicates::str::contains("export TOKEN='b'"))
        .stderr(predicates::str::contains("TOKEN (o)").not());
}

#[test]
fn test_set_git_cancel_shows_cancelled_progress() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    fs::write(
        dir.path().join("lade.yml"),
        ".:\n  SSH_AUTH_SOCK: \"\"\n\"^git \":\n  SSH_AUTH_SOCK: ~\n",
    )
    .unwrap();
    common::lade(home.path())
        .current_dir(dir.path())
        .args(["set", "git status"])
        .assert()
        .success()
        .stdout(predicates::str::contains("export SSH_AUTH_SOCK").not())
        .stderr(predicates::str::contains("SSH_AUTH_SOCK (u)").not());
}

#[test]
fn test_set_silent_hides_hydration_progress() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    fs::write(
        dir.path().join("lade.yml"),
        "\"echo\":\n  \".\":\n    silent: true\n  KEY: val\n",
    )
    .unwrap();
    common::lade(home.path())
        .current_dir(dir.path())
        .args(["set", "echo hi"])
        .assert()
        .success()
        .stdout(predicates::str::contains("export KEY="))
        .stderr(predicates::str::contains("KEY").not());
}

#[test]
fn test_set_without_silent_shows_hydration_progress() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    fs::write(dir.path().join("lade.yml"), "\"echo\":\n  KEY: val\n").unwrap();
    common::lade(home.path())
        .current_dir(dir.path())
        .args(["set", "echo hi"])
        .assert()
        .success()
        .stderr(predicates::str::contains("Raw: KEY").not());
}

#[test]
#[cfg(unix)]
fn test_set_with_vault_http() {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::os::unix::fs::PermissionsExt;
    use std::thread;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let host = listener.local_addr().unwrap().to_string();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buf = [0u8; 8192];
        let _ = stream.read(&mut buf);
        let body = r#"{"data":{"data":{"password":"vault_injected"}}}"#;
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(resp.as_bytes());
    });
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    let installs = tempdir().unwrap();
    let dest_dir = installs.path().join("vault/1.17.6");
    fs::create_dir_all(&dest_dir).unwrap();
    let dest = dest_dir.join("vault");
    fs::write(&dest, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&dest, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(
        dir.path().join("lade.yml"),
        format!("\"vault.*\":\n  PASSWORD: \"vault://{host}/secret/myapp/password\"\n"),
    )
    .unwrap();
    common::lade(home.path())
        .current_dir(dir.path())
        .env("MISE_INSTALLS_DIR", installs.path())
        .env("VAULT_TOKEN", "s.token")
        .env("LADE_VAULT_HTTP", "1")
        .args(["set", "vault cmd"])
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "export PASSWORD='vault_injected'",
        ));
    server.join().unwrap();
}

#[test]
fn test_set_skips_agent_when_rules() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    fs::write(
        dir.path().join("lade.yml"),
        "\"mycmd\":\n  \".\":\n    when: agent\n  SECRET: agentsecret\n",
    )
    .unwrap();
    common::lade(home.path())
        .current_dir(dir.path())
        .args(["set", "mycmd"])
        .assert()
        .success()
        .stdout(predicates::str::contains("export SECRET").not());
}

#[test]
fn test_set_fish_still_evals_in_the_interactive_shell() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    fs::write(
        dir.path().join("lade.yml"),
        "\"mycmd\":\n  SECRET: mysecret\n",
    )
    .unwrap();
    let out = common::lade_in(home.path(), "fish")
        .current_dir(dir.path())
        .args(["set", "mycmd"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8_lossy(&out);
    assert!(
        stdout.contains("set --global --export SECRET 'mysecret'"),
        "preexec must keep fish set() syntax: {stdout}"
    );
    assert!(
        !stdout.contains("--no-config"),
        "preexec must not switch the interactive shell to --no-config: {stdout}"
    );
}

#[test]
#[cfg(unix)]
fn test_set_marks_hub_hit_cached_until_prune() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    let secret = dir.path().join("secret.json");
    fs::write(&secret, r#"{"token":"first-value"}"#).unwrap();
    let uri = format!("file://{}?query=.token", secret.display());
    fs::write(
        dir.path().join("lade.yml"),
        format!("\"echo\":\n  KEY: \"{uri}\"\n"),
    )
    .unwrap();

    let first = common::lade(home.path())
        .current_dir(dir.path())
        .args(["set", "echo hi"])
        .assert()
        .success()
        .get_output()
        .clone();
    let first_out = String::from_utf8_lossy(&first.stdout);
    let first_err = String::from_utf8_lossy(&first.stderr);
    assert!(first_out.contains("first-value"), "{first_out}");
    assert!(!first_err.contains("KEY (c)"), "{first_err}");
    let listed = common::lade(home.path())
        .current_dir(dir.path())
        .args(["ttl"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let listed = String::from_utf8_lossy(&listed);
    assert!(listed.contains("KEY"), "{listed}");

    fs::write(&secret, r#"{"token":"second-value"}"#).unwrap();
    let second = common::lade(home.path())
        .current_dir(dir.path())
        .args(["set", "echo hi"])
        .assert()
        .success()
        .get_output()
        .clone();
    let second_out = String::from_utf8_lossy(&second.stdout);
    let second_err = String::from_utf8_lossy(&second.stderr);
    assert!(
        second_out.contains("first-value") && !second_out.contains("second-value"),
        "{second_out}"
    );
    assert!(second_err.contains("KEY (c)"), "{second_err}");

    common::lade(home.path())
        .current_dir(dir.path())
        .args(["log", "prune", "--hub"])
        .assert()
        .success();

    let third = common::lade(home.path())
        .current_dir(dir.path())
        .args(["set", "echo hi"])
        .assert()
        .success()
        .get_output()
        .clone();
    let third_out = String::from_utf8_lossy(&third.stdout);
    let third_err = String::from_utf8_lossy(&third.stderr);
    assert!(third_out.contains("second-value"), "{third_out}");
    assert!(!third_err.contains("KEY (c)"), "{third_err}");
}

#[test]
#[cfg(unix)]
fn test_set_caches_shell_when_body_has_ttl() {
    assert_shell_cache(
        "\"echo\":\n  \".\":\n    ttl: 5m\n  KEY: \"sh://cat {secret}\"\n",
        None,
        true,
    );
}

#[test]
#[cfg(unix)]
fn test_set_skips_shell_without_ttl() {
    assert_shell_cache("\"echo\":\n  KEY: \"sh://cat {secret}\"\n", None, false);
}

#[test]
#[cfg(unix)]
fn test_set_caches_shell_when_session_ttl() {
    assert_shell_cache(
        "\"echo\":\n  KEY: \"sh://cat {secret}\"\n",
        Some("5m"),
        true,
    );
}

#[test]
#[cfg(unix)]
fn test_yaml_off_wins_over_session_ttl() {
    assert_shell_cache(
        "\"echo\":\n  \".\":\n    ttl: off\n  KEY: \"sh://cat {secret}\"\n",
        Some("2h"),
        false,
    );
}

#[test]
fn test_cache_set_marks_hub_window() {
    let home = tempdir().unwrap();
    let dir = tempdir().unwrap();
    common::lade(home.path())
        .current_dir(dir.path())
        .args(["ttl", "set", "2h"])
        .assert()
        .success()
        .stderr(predicates::str::contains("ttl 2h"))
        .stdout(predicates::str::contains("export").not());
    let listed = common::lade(home.path())
        .current_dir(dir.path())
        .args(["ttl"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let listed = String::from_utf8_lossy(&listed);
    assert!(listed.contains("window: 2h"), "{listed}");
    common::lade(home.path())
        .current_dir(dir.path())
        .args(["ttl", "unset"])
        .assert()
        .success()
        .stderr(predicates::str::contains("ttl cleared"));
}

#[test]
fn test_cache_set_rejects_over_24h() {
    let home = tempdir().unwrap();
    common::lade(home.path())
        .args(["ttl", "set", "25h"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("24h"));
}

#[cfg(unix)]
fn assert_shell_cache(yml: &str, session_ttl: Option<&str>, expect_hit: bool) {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    let secret = dir.path().join("secret.txt");
    fs::write(&secret, "first-value").unwrap();
    let yml = yml.replace("{secret}", &secret.display().to_string());
    fs::write(dir.path().join("lade.yml"), yml).unwrap();
    let mut first = common::lade(home.path());
    first.current_dir(dir.path()).args(["set", "echo hi"]);
    if let Some(ttl) = session_ttl {
        common::lade(home.path())
            .current_dir(dir.path())
            .args(["ttl", "set", ttl])
            .assert()
            .success();
    }
    let first = first.assert().success().get_output().clone();
    let first_out = String::from_utf8_lossy(&first.stdout);
    assert!(first_out.contains("first-value"), "{first_out}");

    fs::write(&secret, "second-value").unwrap();
    let mut second = common::lade(home.path());
    second.current_dir(dir.path()).args(["set", "echo hi"]);
    let second = second.assert().success().get_output().clone();
    let second_out = String::from_utf8_lossy(&second.stdout);
    let second_err = String::from_utf8_lossy(&second.stderr);
    if expect_hit {
        assert!(
            second_out.contains("first-value") && !second_out.contains("second-value"),
            "{second_out}"
        );
        assert!(second_err.contains("KEY (c)"), "{second_err}");
    } else {
        assert!(second_out.contains("second-value"), "{second_out}");
        assert!(!second_err.contains("KEY (c)"), "{second_err}");
    }
}

#[test]
#[cfg(unix)]
fn unset_window_refetches_shell_name() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    let secret = dir.path().join("secret.txt");
    fs::write(&secret, "first-value").unwrap();
    fs::write(
        dir.path().join("lade.yml"),
        format!("\"echo\":\n  KEY: \"sh://cat {}\"\n", secret.display()),
    )
    .unwrap();
    let lade = |args: &[&str]| {
        let out = common::lade(home.path())
            .current_dir(dir.path())
            .args(args)
            .assert()
            .success()
            .get_output()
            .clone();
        (
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    lade(&["ttl", "set", "5m"]);
    let (first, _) = lade(&["set", "echo hi"]);
    assert!(first.contains("first-value"), "{first}");
    lade(&["ttl", "unset"]);
    fs::write(&secret, "second-value").unwrap();
    let (second, second_err) = lade(&["set", "echo hi"]);
    lade(&["ttl", "forget"]);
    assert!(second.contains("second-value"), "{second}");
    assert!(!second_err.contains("KEY (c)"), "{second_err}");
}

#[test]
fn raw_only_rule_never_starts_the_hub() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    fs::write(
        dir.path().join("lade.yml"),
        "\"^true$\":\n  KEY: plain-value\n",
    )
    .unwrap();
    common::lade(home.path())
        .current_dir(dir.path())
        .args(["--", "true"])
        .assert()
        .success();
    common::lade(home.path())
        .current_dir(dir.path())
        .args(["ttl"])
        .assert()
        .success()
        .stdout(predicates::str::contains("hub: down"));
}

/// One fetch per ttl, for a value the command never receives by its own name.
#[test]
#[cfg(unix)]
fn a_private_binding_is_served_from_the_hub() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    let calls = dir.path().join("calls");
    fs::write(
        dir.path().join("lade.yml"),
        format!(
            "\"echo\":\n  \".\":\n    ttl: 5m\n  .TOKEN: \"sh://echo x >> {}; printf private-value\"\n  AUTH: \"Bearer ${{TOKEN}}\"\n",
            calls.display()
        ),
    )
    .unwrap();
    for _ in 0..2 {
        let out = common::lade(home.path())
            .current_dir(dir.path())
            .args(["set", "echo hi"])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let out = String::from_utf8_lossy(&out);
        assert!(out.contains("Bearer private-value"), "{out}");
        assert!(!out.contains("export TOKEN"), "{out}");
        assert!(!out.contains("'TOKEN'"), "{out}");
    }
    common::lade(home.path())
        .current_dir(dir.path())
        .args(["ttl", "forget"])
        .assert()
        .success();
    assert_eq!(fs::read_to_string(&calls).unwrap().lines().count(), 1);
}
