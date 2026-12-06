use super::*;

const LOCK: &str =
    "[[tools.\"aqua:1password/cli\"]]\nversion = \"2.39.0\"\nbackend = \"aqua:1password/cli\"\n";

struct Repo {
    dir: tempfile::TempDir,
    home: tempfile::TempDir,
    cache: tempfile::TempDir,
}

fn repo(yaml: &str) -> Repo {
    let repo = Repo {
        dir: tempdir().unwrap(),
        home: tempdir().unwrap(),
        cache: tempdir().unwrap(),
    };
    git_init(repo.dir.path());
    std::fs::write(repo.dir.path().join("lade.yml"), yaml).unwrap();
    repo
}

fn prepare_in(repo: &Repo, command: &str) -> Result<Outcome, Error> {
    temp_env::with_vars(
        [
            ("HOME", Some(repo.home.path())),
            ("LADE_CACHE_DIR", Some(repo.cache.path())),
        ],
        || {
            let config = LadeFile::build(repo.dir.path().to_path_buf()).unwrap();
            block_on(prepare(
                &config,
                command,
                repo.dir.path(),
                &None,
                Audience::Human,
            ))
        },
    )
}

const RANGED: &str = ".:\n  op: mise://aqua/1password/cli@>=2.18.0\n";

#[test]
fn mise_in_a_lade_lock_repo_reads_the_locked_pins_above_the_users_config() {
    let repo = repo(RANGED);
    let lock = repo.dir.path().join("lade.lock");
    std::fs::write(&lock, LOCK).unwrap();
    let out = prepare_in(&repo, "mise install").unwrap();
    let names: Vec<std::path::PathBuf> =
        std::env::split_paths(out.env.get("MISE_OVERRIDE_CONFIG_FILENAMES").unwrap()).collect();
    let manifest = names.last().unwrap();
    let local = names
        .iter()
        .position(|name| name.as_os_str() == "mise.local.toml");
    assert!(
        local.is_some_and(|at| at < names.len() - 1),
        "the user's project configs stay, below Lade's: {names:?}"
    );
    let body = std::fs::read_to_string(manifest).unwrap();
    assert!(body.contains("\"2.39.0\""), "{body}");
    assert!(!body.contains(">="), "{body}");
    for hidden in [
        "MISE_GLOBAL_CONFIG_FILE",
        "MISE_CONFIG_DIR",
        "MISE_IGNORED_CONFIG_PATHS",
        "MISE_SHIMS_DIR",
    ] {
        assert!(!out.env.contains_key(hidden), "{hidden}");
    }
    let copy = manifest.with_file_name("mise.lock");
    assert!(!copy.is_symlink(), "the lock is copied, not linked");
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), LOCK);
    std::fs::write(&copy, "written by mise").unwrap();
    assert_eq!(std::fs::read_to_string(&lock).unwrap(), LOCK);
}

#[test]
fn mise_in_a_lade_lock_repo_refuses_a_range_the_lock_does_not_hold() {
    let repo = repo(RANGED);
    std::fs::write(repo.dir.path().join("lade.lock"), "").unwrap();
    let err = prepare_in(&repo, "mise ls").unwrap_err().to_string();
    assert!(err.contains("lade setup"), "{err}");
}

#[test]
fn mise_that_writes_the_repo_versions_is_refused_in_a_lade_lock_repo() {
    let repo = repo(RANGED);
    std::fs::write(repo.dir.path().join("lade.lock"), LOCK).unwrap();
    for command in [
        "mise use aqua:jqlang/jq@1.8.1",
        "mise unuse aqua:jqlang/jq",
        "mise lock",
        "mise upgrade --bump",
        "mise upgrade -b",
        "mise rm aqua:jqlang/jq",
        "mise remove aqua:jqlang/jq",
        "mise -C . use jq@1",
        "mise --log-level debug use jq@1",
    ] {
        let err = prepare_in(&repo, command).unwrap_err().to_string();
        assert!(err.contains("lade update"), "{command}: {err}");
    }
    for command in [
        "mise use -g aqua:jqlang/jq@1.8.1",
        "mise use --path other.toml jq@1",
        "mise upgrade",
        "mise lock -g",
        "mise run lock",
        "mise exec -- mise lock",
    ] {
        assert!(prepare_in(&repo, command).is_ok(), "{command}");
    }
}

#[test]
fn mise_in_a_mise_plane_runs_untouched() {
    let repo = repo(RANGED);
    std::fs::write(
        repo.dir.path().join("mise.toml"),
        "[tools]\nnode = \"24.16.0\"\n",
    )
    .unwrap();
    std::fs::write(repo.dir.path().join("mise.lock"), LOCK).unwrap();
    std::fs::write(repo.dir.path().join("lade.lock"), LOCK).unwrap();
    let out = prepare_in(&repo, "mise use aqua:jqlang/jq@1.8.1").unwrap();
    assert!(out.is_empty(), "{:?}", out.env);
}

#[test]
fn mise_where_no_lade_lock_exists_runs_untouched() {
    let repo = repo(RANGED);
    let out = prepare_in(&repo, "mise install").unwrap();
    assert!(out.is_empty(), "{:?}", out.env);
}

#[test]
fn the_manifest_names_every_tool_the_lock_holds_whichever_walk_runs_mise() {
    let repo = repo(RANGED);
    let lock = format!(
        "{LOCK}[[tools.\"aqua:jqlang/jq\"]]\nversion = \"1.7.1\"\nbackend = \"aqua:jqlang/jq\"\n"
    );
    std::fs::write(repo.dir.path().join("lade.lock"), lock).unwrap();
    let out = prepare_in(&repo, "mise ls").unwrap();
    let names: Vec<std::path::PathBuf> =
        std::env::split_paths(out.env.get("MISE_OVERRIDE_CONFIG_FILENAMES").unwrap()).collect();
    let body = std::fs::read_to_string(names.last().unwrap()).unwrap();
    assert!(body.contains("\"2.39.0\""), "{body}");
    assert!(body.contains("\"aqua:jqlang/jq\" = \"1.7.1\""), "{body}");
}

#[test]
fn a_conf_d_file_is_named_and_an_exported_list_is_kept() {
    let repo = repo(RANGED);
    std::fs::write(repo.dir.path().join("lade.lock"), LOCK).unwrap();
    let conf_d = repo.dir.path().join("mise/conf.d");
    std::fs::create_dir_all(&conf_d).unwrap();
    std::fs::write(conf_d.join("tools.toml"), "[tools]\n").unwrap();
    let names = |out: Outcome| -> Vec<String> {
        std::env::split_paths(out.env.get("MISE_OVERRIDE_CONFIG_FILENAMES").unwrap())
            .map(|name| name.display().to_string())
            .collect()
    };
    let own = names(prepare_in(&repo, "mise ls").unwrap());
    assert!(
        own.contains(&"mise/conf.d/tools.toml".to_string()),
        "{own:?}"
    );
    let theirs = temp_env::with_var("MISE_OVERRIDE_CONFIG_FILENAMES", Some("team.toml"), || {
        names(prepare_in(&repo, "mise ls").unwrap())
    });
    assert_eq!(theirs.len(), 2, "{theirs:?}");
    assert_eq!(theirs[0], "team.toml");
}
