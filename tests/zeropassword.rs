#![cfg(unix)]

//! `0p://` from the yaml to the command, with a fake `0p` first on `PATH`.

mod common;

use std::fs;
use std::path::PathBuf;
use tempfile::{TempDir, tempdir};

const VALUE: &str = "stored-value-000001";

struct Repo {
    dir: TempDir,
    home: TempDir,
    bin: TempDir,
}

impl Repo {
    /// `script` is what `0p` does once it wrote its arguments down.
    fn new(yaml: &str, script: &str) -> Self {
        let repo = Self {
            dir: tempdir().unwrap(),
            home: tempdir().unwrap(),
            bin: tempdir().unwrap(),
        };
        common::write_yml(repo.dir.path(), yaml);
        common::fake_cli(
            &repo.bin,
            "0p",
            &format!("echo \"$*\" >> '{}'\n{script}", repo.calls().display()),
        );
        repo
    }

    fn calls(&self) -> PathBuf {
        self.bin.path().join("calls")
    }

    fn lade(&self) -> assert_cmd::Command {
        let mut cmd = common::lade(self.home.path());
        cmd.current_dir(self.dir.path()).env(
            "PATH",
            format!("{}:/usr/bin:/bin", self.bin.path().display()),
        );
        cmd
    }
}

fn answers(value: &str) -> String {
    format!("cat >/dev/null\nprintf '{value}'")
}

#[test]
fn a_value_reaches_the_command_and_is_masked_in_its_output() {
    let repo = Repo::new(
        "\"^test\":\n  API_TOKEN: 0p://Personal/Example/password\n",
        &answers(VALUE),
    );
    let line = "test \"$API_TOKEN\" = stored-value-000001 && echo \"got $API_TOKEN\"";
    let out = repo.lade().args(["--", line]).assert().success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).into_owned();
    assert!(stdout.contains("got ${API_TOKEN:-REDACTED}"), "{stdout}");
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).into_owned();
    assert!(!stderr.contains(VALUE), "{stderr}");
}

#[test]
fn a_value_is_in_no_log() {
    let repo = Repo::new(
        "\"^true\":\n  API_TOKEN: 0p://Personal/Example/password\n",
        &answers(VALUE),
    );
    let out = repo
        .lade()
        .env("LADE_LOG", "trace")
        .env("RUST_LOG", "trace")
        .env("ZEROPASSWORD_SERVICE_ACCOUNT", "synthetic-job-line")
        .args(["--", "true"])
        .assert()
        .success();
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).into_owned();
    let rows = common::log_rows(repo.home.path(), repo.dir.path()).to_string();
    assert!(rows.contains("0p://Personal/Example/password"), "{rows}");
    for text in [stderr, rows, fs::read_to_string(repo.calls()).unwrap()] {
        assert!(!text.contains(VALUE), "{text}");
        assert!(!text.contains("synthetic-job-line"), "{text}");
    }
}

#[test]
fn line_breaks_and_edges_reach_the_command_as_stored() {
    let repo = Repo::new(
        "\"^printf\":\n  KEY: 0p://Personal/Example/key\n",
        &answers(" one\\n\\n  two \\303\\251\\n"),
    );
    let seen = repo.dir.path().join("seen");
    let line = format!("printf %s \"$KEY\" > '{}'", seen.display());
    repo.lade().args(["--", &line]).assert().success();
    assert_eq!(fs::read_to_string(seen).unwrap(), " one\n\n  two é\n");
}

#[test]
fn a_missing_field_stops_the_command_and_is_named() {
    let repo = Repo::new(
        "\"^touch\":\n  A: 0p://Personal/Example/password\n  B: 0p://Personal/Example/absent\n",
        r#"cat >/dev/null
printf %s '{"status":"error","detail":{"message":"this item holds no \"absent\" to read"}}'
exit 2"#,
    );
    let marker = repo.dir.path().join("ran");
    let out = repo
        .lade()
        .args(["--", "touch", marker.to_str().unwrap()])
        .assert()
        .failure();
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).into_owned();
    assert!(stderr.contains("absent"), "{stderr}");
    assert!(!marker.exists());
}

#[test]
fn op_still_goes_to_1password() {
    let repo = Repo::new(
        "\"^test\":\n  OURS: 0p://Personal/Example/password\n  THEIRS: op://my.1password.com/vault/item/field\n",
        &answers("from-zero"),
    );
    let installs = repo.dir.path().join("installs");
    let op = tempdir().unwrap();
    common::fake_cli(&op, "op", "cat >/dev/null\nprintf from-one");
    common::seed_store_cli(&installs, "op", "2.31.1", &op.path().join("op"));
    fs::write(
        repo.dir.path().join("lade.lock"),
        "[[tools.op]]\nversion = \"2.31.1\"\nbackend = \"aqua:1password/cli\"\n",
    )
    .unwrap();
    repo.lade()
        .env("MISE_INSTALLS_DIR", &installs)
        .args(["--", "test $OURS:$THEIRS = from-zero:from-one"])
        .assert()
        .success();
    let calls = fs::read_to_string(repo.calls()).unwrap();
    assert_eq!(calls.lines().count(), 1, "{calls}");
}

#[test]
fn setup_names_a_missing_0p() {
    let repo = Repo::new(
        "\"^true\":\n  A: 0p://Personal/Example/password\n",
        "exit 1",
    );
    common::init_git(repo.dir.path());
    let setup = |repo: &Repo| {
        let out = repo.lade().env("CI", "1").arg("setup").output().unwrap();
        String::from_utf8_lossy(&out.stderr).into_owned()
    };
    let found = setup(&repo);
    assert!(!found.contains("not on your PATH"), "{found}");
    fs::remove_file(repo.bin.path().join("0p")).unwrap();
    let missing = setup(&repo);
    assert!(missing.contains("`0p` is not on your PATH"), "{missing}");
}
