//! One mise config per lock, naming each tool of the lock at its locked
//! version. mise tracks every config it loads and prunes the installs no
//! tracked config selects, so this config keeps Lade's installs. In a repo
//! Lade locks with `lade.lock`, it is also the view a `mise` command gets.

use std::path::{Path, PathBuf};

use super::error::Error;
use super::install;
use super::lock;
use super::project::{self, ProjectTool};
use super::spec::Spec;

const CONFIG: &str = "mise.toml";
const LOCK_COPY: &str = "mise.lock";
const SOURCE: &str = "lock-path";

/// Under Lade's mise cache, which a line's unset never deletes.
fn root() -> PathBuf {
    crate::cache::root().join("mise").join("manifest")
}

fn dir_for(lock: &Path) -> PathBuf {
    root().join(crate::cache::path_key(lock))
}

/// Writes the config of `lock` and returns its path: every tool the lock
/// holds, whichever walk wrote it, with the options `pins` give. The lock is
/// copied beside it, never linked: a `mise` command that updates the lock
/// next to its config then writes the copy, not the repo's lock.
pub fn write(lock_path: &Path, pins: &[(String, Spec)]) -> Result<PathBuf, Error> {
    let io = |e: std::io::Error| Error::install(e.to_string());
    let dir = dir_for(lock_path);
    std::fs::create_dir_all(&dir).map_err(io)?;
    // Before the config: the hub deletes a dir with no lock path.
    let source = std::path::absolute(lock_path).map_err(io)?;
    crate::cache::write_if_changed(&dir.join(SOURCE), source.to_string_lossy().as_bytes())
        .map_err(io)?;
    // § c7e3k6den@fdvej
    let locked: Vec<ProjectTool> = lock::read_tools(lock_path)
        .ok_or_else(|| Error::install(format!("cannot read or parse {}", lock_path.display())))?
        .into_iter()
        .map(|slot| ProjectTool {
            key: slot.name,
            version: slot.version,
        })
        .collect();
    let config = dir.join(CONFIG);
    crate::cache::write_if_changed(&config, project::compose_toml(&locked, pins).as_bytes())
        .map_err(io)?;
    // § end c7e3k6den
    // § nk50pnegy.e@gdg1a
    let bytes = std::fs::read(lock_path).map_err(io)?;
    crate::cache::write_if_changed(&dir.join(LOCK_COPY), &bytes).map_err(io)?;
    // § end nk50pnegy.e
    Ok(config)
}

/// mise 2026.12.2's project config filenames, lowest precedence first. The
/// override replaces them, and a `conf.d/*.toml` glob in it loads nothing.
const FILENAMES: &[&str] = &[
    ".config/mise/conf.d",
    ".config/mise/config.toml",
    ".config/mise.toml",
    ".mise/conf.d",
    ".mise/config.toml",
    "mise/conf.d",
    "mise/config.toml",
    "mise.toml",
    ".mise.toml",
    ".config/mise/config.local.toml",
    ".config/mise.local.toml",
    ".mise/config.local.toml",
    "mise/config.local.toml",
    "mise.local.toml",
    ".mise.local.toml",
];

/// The config filenames a `mise` command reads in `cwd`: the user's own, or
/// the ones they export, then `manifest` above them all.
pub fn config_filenames(cwd: &Path, manifest: &Path) -> Result<std::ffi::OsString, Error> {
    let mut names: Vec<PathBuf> = match std::env::var_os("MISE_OVERRIDE_CONFIG_FILENAMES") {
        Some(theirs) if !theirs.is_empty() => std::env::split_paths(&theirs).collect(),
        _ => {
            let mut names = Vec::new();
            for name in FILENAMES {
                if !name.ends_with("conf.d") {
                    names.push(PathBuf::from(name));
                    continue;
                }
                let mut found = std::collections::BTreeSet::new();
                for dir in cwd.ancestors() {
                    let Ok(entries) = std::fs::read_dir(dir.join(name)) else {
                        continue;
                    };
                    for entry in entries.flatten() {
                        let file = entry.file_name();
                        if Path::new(&file)
                            .extension()
                            .is_some_and(|ext| ext == "toml")
                        {
                            found.insert(Path::new(name).join(file));
                        }
                    }
                }
                names.extend(found);
            }
            names
        }
    };
    names.push(manifest.to_path_buf());
    std::env::join_paths(names).map_err(|e| Error::install(e.to_string()))
}

/// mise forgets a tracked config it has not loaded for a while, so loading
/// it again keeps it tracked.
pub fn track(config: &Path) -> Result<(), Error> {
    let dir = config
        .parent()
        .ok_or_else(|| Error::install(format!("{} has no parent", config.display())))?;
    let mut cmd = std::process::Command::new(super::ensure::mise_program()?);
    // The cache's own `mise` dir is a config dir to mise: ignoring it would
    // ignore the manifest too, and mise would track nothing.
    let ignored: Vec<PathBuf> = project::isolate_config_paths(dir)
        .into_iter()
        .filter(|path| !config.starts_with(path))
        .collect();
    install::isolate(&mut cmd, &ignored);
    let output = cmd
        .args(["config", "ls"])
        .env("MISE_GLOBAL_CONFIG_FILE", config)
        .env("MISE_CONFIG_DIR", dir)
        .env("MISE_TRUSTED_CONFIG_PATHS", dir)
        .env("MISE_QUIET", "1")
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| Error::missing_mise(e.to_string()))?;
    if output.status.success() {
        return Ok(());
    }
    Err(Error::install(install::failure_detail(
        &output,
        &["config".to_string(), "ls".to_string()],
    )))
}

/// Loads every config whose lock still exists and deletes the others, so
/// mise forgets them and may prune what only they kept.
pub fn refresh_all() -> Vec<String> {
    let root = root();
    let entries = match std::fs::read_dir(&root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(e) => return vec![format!("{}: {e}", root.display())],
    };
    let mut failures = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        // § c7e3k6den.b@q7fcv
        let outcome = match std::fs::read_to_string(dir.join(SOURCE)).map(PathBuf::from) {
            Ok(lock) if lock.is_file() => track(&dir.join(CONFIG)).map_err(|e| e.to_string()),
            Ok(_) => std::fs::remove_dir_all(&dir).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
            }
            Err(e) => Err(e.to_string()),
        };
        // § end c7e3k6den.b
        if let Err(e) = outcome {
            failures.push(format!("{}: {e}", dir.display()));
        }
    }
    failures
}
