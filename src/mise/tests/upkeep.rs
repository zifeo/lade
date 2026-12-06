use super::*;

#[cfg(unix)]
fn with_stub_mise<T>(body: &str, run: impl FnOnce(&std::path::Path) -> T) -> T {
    let dir = tempdir().unwrap();
    let stub = dir.path().join("stub");
    std::fs::create_dir_all(&stub).unwrap();
    write_exec(
        &stub.join("mise"),
        &format!(
            "if [ \"$1\" = \"--version\" ]; then printf '%s\\n' 'mise 2024.8.12'; exit 0; fi\n{body}"
        ),
    );
    let path = format!("{}:/usr/bin:/bin", stub.display());
    temp_env::with_vars(
        [
            ("PATH", Some(path.as_str())),
            ("LADE_MISE", None),
            ("MISE_MINIMUM_RELEASE_AGE", None),
            ("MISE_MINIMUM_RELEASE_AGE_EXCLUDES", None),
            (
                "LADE_CACHE_DIR",
                Some(dir.path().join("cache").to_str().unwrap()),
            ),
        ],
        || run(dir.path()),
    )
}

#[cfg(unix)]
#[test]
fn the_release_age_of_the_users_mise_reaches_the_version_queries() {
    let env = with_stub_mise(
        r#"printf '%s\n' '{"minimum_release_age":"3 days","minimum_release_age_excludes":["aqua:jqlang/jq","core:node"]}'"#,
        |dir| release_age_env(dir).unwrap(),
    );
    assert_eq!(
        env,
        vec![
            ("MISE_MINIMUM_RELEASE_AGE".to_string(), "3 days".to_string()),
            (
                "MISE_MINIMUM_RELEASE_AGE_EXCLUDES".to_string(),
                "aqua:jqlang/jq,core:node".to_string()
            ),
        ]
    );
}

#[cfg(unix)]
#[test]
fn an_exported_release_age_is_left_to_the_environment() {
    let env = with_stub_mise(
        r#"printf '%s\n' '{"minimum_release_age":"3 days","minimum_release_age_excludes":["core:node"]}'"#,
        |dir| {
            temp_env::with_var("MISE_MINIMUM_RELEASE_AGE", Some("30d"), || {
                release_age_env(dir).unwrap()
            })
        },
    );
    assert_eq!(
        env,
        vec![(
            "MISE_MINIMUM_RELEASE_AGE_EXCLUDES".to_string(),
            "core:node".to_string()
        )]
    );
}

#[cfg(unix)]
#[test]
fn a_release_age_mise_reports_in_another_shape_fails_the_resolve() {
    for body in [
        r#"printf '%s\n' '{"minimum_release_age":3}'"#,
        r#"printf '%s\n' '{"minimum_release_age_excludes":"core:node"}'"#,
        r#"printf '%s\n' '{"minimum_release_age_excludes":[1]}'"#,
    ] {
        let err = with_stub_mise(body, |dir| release_age_env(dir).unwrap_err().to_string());
        assert!(err.contains("minimum_release_age"), "{body}: {err}");
    }
}

#[cfg(unix)]
#[test]
fn no_release_age_set_adds_nothing() {
    let env = with_stub_mise(r#"printf '%s\n' '{}'"#, |dir| release_age_env(dir).unwrap());
    assert!(env.is_empty(), "{env:?}");
}

#[cfg(unix)]
#[test]
fn a_mise_that_cannot_report_its_settings_fails_the_resolve() {
    let err = with_stub_mise("echo 'config not trusted' >&2; exit 1", |dir| {
        release_age_env(dir).unwrap_err().to_string()
    });
    assert!(err.contains("config not trusted"), "{err}");
}

#[cfg(unix)]
#[test]
fn the_daily_refresh_loads_live_manifests_and_drops_orphans() {
    with_stub_mise(
        r#"printf '%s\n' "$MISE_GLOBAL_CONFIG_FILE" >> "$LADE_CACHE_DIR/loaded"
printf '%s\n' "${MISE_IGNORED_CONFIG_PATHS:-}" >> "$LADE_CACHE_DIR/ignored""#,
        |dir| {
            let live = dir.join("live.lock");
            let gone = dir.join("gone.lock");
            std::fs::write(&live, "").unwrap();
            std::fs::write(&gone, "").unwrap();
            let pin = vec![(
                "op".to_string(),
                parse("mise://aqua/1password/cli@2.39.0").unwrap(),
            )];
            let kept = manifest::write(&live, &pin).unwrap();
            let dropped = manifest::write(&gone, &pin).unwrap();
            std::fs::remove_file(&gone).unwrap();
            assert!(manifest::refresh_all().is_empty());
            assert!(kept.is_file());
            assert!(!dropped.exists());
            let loaded = std::fs::read_to_string(dir.join("cache/loaded")).unwrap();
            assert_eq!(loaded.trim(), kept.display().to_string());
            let ignored = std::fs::read_to_string(dir.join("cache/ignored")).unwrap();
            for path in std::env::split_paths(ignored.trim()) {
                assert!(
                    !kept.starts_with(&path),
                    "mise must not ignore the config it loads: {}",
                    path.display()
                );
            }
        },
    );
}
