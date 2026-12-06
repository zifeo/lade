use super::common;
use super::support::*;
use predicates::prelude::PredicateBooleanExt;
use std::fs;
use tempfile::tempdir;

#[cfg(unix)]
#[test]
fn set_mise_in_a_mise_plane_leaves_mise_as_it_is() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    let tickets = home.path().join("tickets");
    fs::create_dir_all(&tickets).unwrap();
    fs::create_dir_all(dir.path().join(".git")).unwrap();
    fs::write(
        dir.path().join("mise.toml"),
        "[tools]\nnode = \"24.16.0\"\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("lade.yml"),
        "^mise:\n  jq: mise://aqua/jqlang/jq@1.7.1\n",
    )
    .unwrap();
    let stdout = common::lade(home.path())
        .current_dir(dir.path())
        .env("LADE_TICKET_DIR", &tickets)
        .args(["set", "mise", "ls"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8_lossy(&stdout);
    for name in [
        "MISE_GLOBAL_CONFIG_FILE",
        "MISE_CONFIG_DIR",
        "MISE_IGNORED_CONFIG_PATHS",
        "MISE_OVERRIDE_CONFIG_FILENAMES",
    ] {
        assert!(export_value(&stdout, name).is_none(), "{name}: {stdout}");
    }
}

#[cfg(unix)]
#[test]
fn set_then_unset_in_a_lade_lock_repo_keeps_the_manifest_and_the_repo_clean() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    let tickets = home.path().join("tickets");
    fs::create_dir_all(&tickets).unwrap();
    fs::create_dir_all(dir.path().join(".git")).unwrap();
    fs::write(
        dir.path().join("lade.yml"),
        "^mise:\n  jq: mise://aqua/jqlang/jq@1.7.1\n",
    )
    .unwrap();
    let lock = "[[tools.\"aqua:jqlang/jq\"]]\nversion = \"1.7.1\"\nbackend = \"aqua:jqlang/jq\"\n";
    fs::write(dir.path().join("lade.lock"), lock).unwrap();
    let set = common::lade(home.path())
        .current_dir(dir.path())
        .env("LADE_TICKET_DIR", &tickets)
        .args(["set", "mise", "ls"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8_lossy(&set);
    let filenames =
        export_value(&stdout, "MISE_OVERRIDE_CONFIG_FILENAMES").expect("Lade's mise config");
    let config_path = std::env::split_paths(&filenames)
        .last()
        .expect("Lade's config is last")
        .display()
        .to_string();
    assert!(
        export_value(&stdout, "MISE_GLOBAL_CONFIG_FILE").is_none(),
        "the user's global config stays: {stdout}"
    );
    assert!(
        config_path.contains("lade-cache"),
        "the config stays in cache: {config_path}"
    );
    assert!(fs::read_to_string(&config_path).unwrap().contains("1.7.1"));
    common::lade(home.path())
        .current_dir(dir.path())
        .env("LADE_TICKET_DIR", &tickets)
        .args(["unset", "mise", "ls"])
        .assert()
        .success();
    assert!(
        std::path::Path::new(&config_path).is_file(),
        "unset keeps the manifest mise tracks"
    );
    assert!(!dir.path().join("mise.toml").exists());
    assert!(!dir.path().join("mise.lock").exists());
    assert_eq!(
        fs::read_to_string(dir.path().join("lade.lock")).unwrap(),
        lock
    );
}

#[cfg(unix)]
#[test]
fn set_jq_pin_exports_store_path_first() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    let installs = dir.path().join("installs");
    let bin = installs.join("jq/1.7.1");
    fs::create_dir_all(&bin).unwrap();
    write_exec(&bin.join("jq"), "echo PINNED");
    write_cached_env(
        home.path(),
        "aqua:jqlang/jq",
        "aqua-jqlang-jq",
        "1.7.1",
        "{}",
    );
    fs::write(
        dir.path().join("lade.yml"),
        "^jq:\n  jq: mise://aqua/jqlang/jq@1.7.1\n",
    )
    .unwrap();
    let stdout = common::lade(home.path())
        .current_dir(dir.path())
        .env("MISE_INSTALLS_DIR", &installs)
        .env("PATH", "/usr/bin")
        .args(["set", "jq", "."])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let stdout = String::from_utf8_lossy(&stdout);
    let path = export_value(&stdout, "PATH").expect("PATH");
    assert!(
        path.starts_with(&format!("{}/", bin.display()))
            || path.starts_with(&format!("{}:", bin.display())),
        "{path}"
    );
}

#[cfg(unix)]
#[test]
fn unset_restores_path_after_jq_pin_set() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    let installs = dir.path().join("installs");
    let bin = installs.join("jq/1.7.1");
    fs::create_dir_all(&bin).unwrap();
    write_exec(&bin.join("jq"), "echo PINNED");
    write_cached_env(
        home.path(),
        "aqua:jqlang/jq",
        "aqua-jqlang-jq",
        "1.7.1",
        "{}",
    );
    fs::write(
        dir.path().join("lade.yml"),
        "^jq:\n  jq: mise://aqua/jqlang/jq@1.7.1\n",
    )
    .unwrap();
    let set_stdout = String::from_utf8_lossy(
        &common::lade(home.path())
            .current_dir(dir.path())
            .env("MISE_INSTALLS_DIR", &installs)
            .env("PATH", "/usr/bin")
            .args(["set", "jq", "."])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone(),
    )
    .into_owned();
    let restore = export_value(&set_stdout, "LADE_RESTORE").expect("LADE_RESTORE");
    let id = export_value(&set_stdout, "LADE_T").expect("LADE_T");
    let unset_stdout = String::from_utf8_lossy(
        &common::lade(home.path())
            .current_dir(dir.path())
            .env("MISE_INSTALLS_DIR", &installs)
            .env("LADE_RESTORE", restore)
            .env("LADE_T", id)
            .args(["unset", "jq", "."])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone(),
    )
    .into_owned();
    assert!(
        unset_stdout.contains("export PATH='/usr/bin'"),
        "{unset_stdout}"
    );
}

#[cfg(unix)]
#[test]
fn set_ignores_project_mise_toml() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    fs::write(
        dir.path().join("lade.yml"),
        "^jq:\n  jq: mise://aqua/jqlang/jq@1.7.1\n",
    )
    .unwrap();
    fs::write(dir.path().join("mise.toml"), "[tools]\njq = \"1.6.0\"\n").unwrap();
    common::lade(home.path())
        .current_dir(dir.path())
        .args(["set", "jq"])
        .assert()
        .stderr(predicates::str::contains("different versions").not());
}
