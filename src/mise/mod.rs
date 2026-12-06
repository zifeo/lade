mod decide;
mod ensure;
mod env;
mod error;
mod fetch;
mod implied;
mod install;
mod lifecycle;
mod lock;
mod lookup;
mod manifest;
mod pin;
mod plane;
mod prepare;
mod project;
mod range;
mod resolve;
mod run;
mod setup;
mod spec;
mod store;
mod toml_merge;
mod unlistable;
mod walk;

#[cfg(test)]
mod tests;

pub use ensure::{ensure_managed, managed_mise_in_play, status_info};
pub use error::Error;
pub use implied::repo_needs_mise;
pub use lifecycle::run_lifecycle_commands;
pub use manifest::refresh_all as refresh_manifests;
pub use pin::{locked_bin, locked_cli_bin};
pub use plane::scan;
pub use prepare::{implied_package, locked_tools, prepare};
pub use run::run_in_repo;
pub use setup::{PinMode, print_pin_update, setup_pins};
pub use spec::{
    argv0, is_user_shell, looks_like_bare_version, looks_like_spec, parse as parse_spec,
};

use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub fn lock_path_in(start: &Path) -> PathBuf {
    match scan(start).lock_path() {
        Some(path) => path.to_path_buf(),
        None => lock::path_in(start),
    }
}

/// The version the lock at `path` holds for `name`, only when it agrees with
/// the pin `uri` names, or with the range a provider URI implies. The lock
/// is read under every name setup may have keyed it by, as a wrap reads it.
pub fn agreed_lock_slot(path: &Path, name: &str, uri: &str) -> Option<String> {
    // § j1mbwadzc.d@zxhzv
    let pin = match lade_sdk::scheme_of(uri).and_then(implied::by_scheme) {
        Some(row) => spec::parse(&row.uri).ok()?,
        None => spec::parse(uri).ok()?,
    };
    let names = store::tool_names(&pin, name, None);
    let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let slot = lock::slot_for(path, &name_refs)?;
    lock::agrees(&slot, &pin.version, &pin.backend_id()).then_some(slot.version)
}

pub fn pin_exact(uri: &str) -> anyhow::Result<String> {
    if !uri.starts_with("mise://") {
        return Ok(uri.to_string());
    }
    let spec = spec::parse(uri).map_err(Error::invalid_spec)?;
    // § h01jcjwrv.c@4kh2w
    if !spec::version_is_floating(&spec.version) {
        return Ok(uri.to_string());
    }
    let version = latest_matching(&spec, &std::env::current_dir()?)?;
    if version.is_empty() {
        anyhow::bail!("mise latest returned nothing for {}", spec.backend_id());
    }
    Ok(spec::replace_version(uri, &version))
}

pub(super) fn latest_matching(spec: &spec::Spec, cwd: &Path) -> anyhow::Result<String> {
    let query = spec.latest_query();
    if spec::version_is_range(&spec.version) {
        let versions = mise_lines(&["ls-remote", &query], cwd)?;
        return Ok(resolve::highest_matching(&spec.version, &versions).unwrap_or_default());
    }
    let lines = mise_lines(&["latest", &query], cwd)?;
    Ok(lines.into_iter().next().unwrap_or_default())
}

fn mise_lines(args: &[&str], cwd: &Path) -> anyhow::Result<Vec<String>> {
    let output = isolated_mise(args)?
        .envs(release_age_env(cwd)?)
        .output()
        .map_err(|e| Error::missing_mise(e.to_string()))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("mise {} failed: {stderr}", args.join(" "));
    }
    Ok(version_tokens(&String::from_utf8_lossy(&output.stdout)))
}

/// A mise query, such as `latest` or `ls-remote`, run with no user config.
pub fn isolated_mise(args: &[&str]) -> anyhow::Result<std::process::Command> {
    let cwd = std::env::current_dir()?;
    let mut cmd = std::process::Command::new(ensure::mise_program()?);
    install::isolate(&mut cmd, &project::isolate_config_paths(&cwd));
    cmd.args(args);
    Ok(cmd)
}

fn version_tokens(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter_map(|line| {
            let token = line.split_whitespace().next()?.trim();
            if token.is_empty() {
                None
            } else {
                Some(token.to_string())
            }
        })
        .collect()
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub env: HashMap<String, String>,
}

impl Outcome {
    pub fn is_empty(&self) -> bool {
        self.env.is_empty()
    }
}

/// The release age the user's mise applies in `cwd`, from their own and the
/// project's mise config, as the environment of an isolated run, which reads
/// neither.
pub(crate) fn release_age_env(cwd: &Path) -> Result<Vec<(String, String)>, Error> {
    // § yh7mc5yqw.a@paank
    // § one fvghrwpwb.d@edd2s
    let output = std::process::Command::new(ensure::mise_program()?)
        .args(["settings", "ls", "--json"])
        .current_dir(cwd)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| Error::missing_mise(e.to_string()))?;
    if !output.status.success() {
        // § yh7mc5yqw.b@t4ym1
        return Err(Error::install(format!(
            "mise could not report its settings in {}: {}",
            cwd.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let settings: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| Error::install(format!("mise settings ls --json: {e}")))?;
    let malformed = |key: &str| {
        Error::install(format!(
            "mise settings ls --json: {key} is not {}",
            if key.ends_with("excludes") {
                "a list of strings"
            } else {
                "a string"
            }
        ))
    };
    let mut env = Vec::new();
    if let Some(age) = settings.get("minimum_release_age") {
        let age = age
            .as_str()
            .ok_or_else(|| malformed("minimum_release_age"))?;
        env.push(("MISE_MINIMUM_RELEASE_AGE".to_string(), age.to_string()));
    }
    let excludes: Vec<&str> = match settings.get("minimum_release_age_excludes") {
        None => Vec::new(),
        Some(list) => list
            .as_array()
            .and_then(|list| list.iter().map(serde_json::Value::as_str).collect())
            .ok_or_else(|| malformed("minimum_release_age_excludes"))?,
    };
    if !excludes.is_empty() {
        env.push((
            "MISE_MINIMUM_RELEASE_AGE_EXCLUDES".to_string(),
            excludes.join(","),
        ));
    }
    // `settings ls` reports config files only. An exported value reaches the
    // run as it is and wins over config in mise, so it must not be replaced.
    env.retain(|(key, _)| std::env::var_os(key).is_none());
    Ok(env)
}
