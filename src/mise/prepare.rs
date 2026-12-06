use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::config::{Audience, Config};

use super::Outcome;
use super::error::Error;
use super::implied;
use super::lock;
use super::lookup;
use super::spec;
use super::store;

pub async fn prepare(
    config: &Config,
    command: &str,
    cwd: &Path,
    saved_user: &Option<String>,
    audience: Audience,
) -> Result<Outcome, Error> {
    let argv0 = spec::argv0(command);
    if let Some(uri) = config
        .command_package_uri(command, saved_user, audience)
        .map_err(match_error)?
    {
        // § vwj3wvrzs.a@h5r4s
        return Err(Error::box_lines([
            format!("{uri} is a setup package, not command access."),
            String::new(),
            "Put apm:// and skills:// on the `.` rule, not on the command.".to_string(),
        ]));
    }
    if spec::is_mise_argv0(argv0) {
        // § aq3qybz6p.e@qar3y
        return intercept_mise(config, saved_user, command, cwd);
    }
    let pins = pins_from(config, command, saved_user, audience)?;
    let mut out = Outcome::default();
    for (key, spec) in &pins {
        // § rtcp7pj7e.b@b3ar6
        if spec::is_user_shell(key) && key != argv0 {
            // § aq3qybz6p.b@8t2n5
            continue;
        }
        let allow_install = key == argv0;
        let extra = super::pin::pin_command(cwd, key, spec.clone(), allow_install, true).await?;
        merge_outcome(&mut out, extra);
    }
    if !pins.iter().any(|(key, _)| key == argv0)
        && let Some(value) = config
            .bare_version_for(command, argv0, saved_user, audience)
            .map_err(match_error)?
    {
        // § aq3qybz6p.d@9zsfj
        return Err(Error::bare_version(argv0, &value));
    }
    let sources = config
        .sources_for_command(command, saved_user, audience)
        .map_err(match_error)?;
    for (key, spec) in implied::pins_for(&sources, &pins) {
        let (key, spec) = yaml_pin_of(config, saved_user, &key, &spec)?.unwrap_or((key, spec));
        // § rtcp7pj7e.b@daed9
        let extra = super::pin::pin_command(cwd, &key, spec, false, false).await?;
        merge_outcome(&mut out, extra);
    }
    Ok(out)
}

/// The yaml pin of an implied CLI on any rule of the walk, as setup reads it.
fn yaml_pin_of(
    config: &Config,
    saved_user: &Option<String>,
    key: &str,
    implied: &spec::Spec,
) -> Result<Option<(String, spec::Spec)>, Error> {
    // § ba4zs2twj.b@v0p2z
    // Setup locks the yaml pin of a CLI even when it sits on a rule this command did not
    // match, so the implied range would ask for a version the lock does not hold.
    for (pin_key, value) in config.pins(saved_user) {
        if pin_key == key {
            return spec::parse(&value)
                .map(|parsed| Some((pin_key, parsed)))
                .map_err(Error::invalid_spec);
        }
        if let Ok(parsed) = spec::parse(&value)
            && parsed.backend_id() == implied.backend_id()
        {
            return Ok(Some((pin_key, parsed)));
        }
    }
    Ok(None)
}

fn merge_outcome(into: &mut Outcome, extra: Outcome) {
    if let Some(path) = extra.env.get("PATH") {
        let first = std::env::split_paths(path)
            .next()
            .unwrap_or_else(|| PathBuf::from("."));
        let current = into
            .env
            .get("PATH")
            .cloned()
            .unwrap_or_else(|| std::env::var("PATH").unwrap_or_default());
        let mut paths = vec![first];
        paths.extend(std::env::split_paths(&current));
        if let Ok(joined) = std::env::join_paths(paths) {
            into.env
                .insert("PATH".to_string(), joined.to_string_lossy().into_owned());
        }
    }
    for (key, value) in extra.env {
        if key == "PATH" {
            continue;
        }
        into.env.entry(key).or_insert(value);
    }
}

fn pins_from(
    config: &Config,
    command: &str,
    saved_user: &Option<String>,
    audience: Audience,
) -> Result<Vec<(String, spec::Spec)>, Error> {
    parse_pins(
        config
            .pins_for_command(command, saved_user, audience)
            .map_err(match_error)?,
    )
}

fn match_error(err: anyhow::Error) -> Error {
    Error::box_lines([format!("{err:#}")])
}

fn parse_pins(pins: Vec<(String, String)>) -> Result<Vec<(String, spec::Spec)>, Error> {
    let mut out = Vec::new();
    for (key, value) in pins {
        match spec::parse(&value) {
            Ok(parsed) => out.push((key, parsed)),
            Err(detail) => return Err(Error::invalid_spec(detail)),
        }
    }
    Ok(out)
}

pub fn implied_package(uri: &str) -> Option<&'static str> {
    lade_sdk::scheme_of(uri).and_then(|scheme| implied::by_scheme(scheme).map(|row| row.key))
}

#[derive(Debug, Clone)]
pub struct LockedTool {
    pub name: String,
    pub version: Option<String>,
    pub present: bool,
}

pub fn locked_tools(cwd: &Path, config: &Config, saved: &Option<String>) -> Vec<LockedTool> {
    let Ok(pins) = walk_pins(config, saved) else {
        return Vec::new();
    };
    let installs = store::installs_dir();
    let mut out = Vec::new();
    for (key, spec) in pins {
        let names = store::tool_names(&spec, &key, None);
        let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let slot = lock::slot_for_walk(cwd, &name_refs);
        let version = slot
            .as_ref()
            .map(|s| s.version.clone())
            .unwrap_or_else(|| spec.version.clone());
        let tool_names = store::tool_names(&spec, &key, slot.as_ref().map(|s| s.name.as_str()));
        let present = lookup::find_cli_dir(&installs, &tool_names, &version, &key).is_some();
        out.push(LockedTool {
            name: key,
            version: Some(version),
            present,
        });
    }
    out
}

/// mise reads no range in a `mise.toml`, and the lock is what setup installed.
fn locked_pins(
    lock: &Path,
    pins: &[(String, spec::Spec)],
) -> Result<Vec<(String, spec::Spec)>, Error> {
    // § nk50pnegy.b@yj6kd
    pins.iter()
        .map(|(key, spec)| {
            if !spec.is_range() {
                return Ok((key.clone(), spec.clone()));
            }
            let names = store::tool_names(spec, key, None);
            let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
            match lock::slot_for(lock, &name_refs)
                .filter(|slot| lock::agrees(slot, &spec.version, &spec.backend_id()))
            {
                Some(slot) => Ok((key.clone(), spec::at_version(spec, &slot.version))),
                None => Err(Error::box_lines([
                    format!(
                        "{key} is pinned to {} and the lock holds no version of it.",
                        spec.version
                    ),
                    String::new(),
                    "Run `lade setup` to lock and install it.".to_string(),
                ])),
            }
        })
        .collect()
}

/// Every pin setup locks for this walk: the yaml's and the implied ones.
fn walk_pins(config: &Config, saved: &Option<String>) -> Result<Vec<(String, spec::Spec)>, Error> {
    let mut pins = parse_pins(config.pins(saved))?;
    let mut sources = config.all_secret_sources(saved);
    sources.extend(config.all_network_sources(saved));
    sources.extend(config.package_uris(saved).into_iter().map(|(_, uri)| uri));
    for (key, spec) in implied::pins_for(&sources, &pins) {
        pins.push((key, spec));
    }
    Ok(pins)
}

/// A `mise` subcommand that would write the repo's versions, which in a
/// `lade.lock` repo live in Lade's config and lock.
fn writes_repo_versions(command: &str) -> Option<String> {
    // § nk50pnegy.c@ppgfv
    let args: Vec<&str> = command
        .split_whitespace()
        .skip(1)
        .take_while(|arg| *arg != "--")
        .collect();
    let mut rest = args.iter();
    let mut sub = None;
    while let Some(arg) = rest.next() {
        match *arg {
            "-C" | "--cd" | "-E" | "--env" | "-j" | "--jobs" | "-P" | "--profile"
            | "--log-level" => {
                rest.next();
            }
            flag if flag.starts_with('-') => {}
            name => {
                sub = Some(name);
                break;
            }
        }
    }
    let sub = sub?;
    let flags: Vec<&str> = rest.copied().collect();
    let has = |names: &[&str]| {
        flags.iter().any(|flag| {
            names
                .iter()
                .any(|name| flag == name || flag.starts_with(&format!("{name}=")))
        })
    };
    let global = has(&["-g", "--global"]);
    let elsewhere = global || has(&["-p", "--path", "-e", "--env"]);
    let writes = match sub {
        "use" | "u" | "unuse" | "rm" | "remove" => !elsewhere,
        "lock" => !global,
        "upgrade" | "up" => has(&["--bump", "-b", "-l"]),
        _ => false,
    };
    writes.then(|| sub.to_string())
}

fn intercept_mise(
    config: &Config,
    saved: &Option<String>,
    command: &str,
    cwd: &Path,
) -> Result<Outcome, Error> {
    // § nk50pnegy.d@3j8ns
    let super::plane::Plane::Lade { lock } = super::plane::scan(cwd).plane else {
        return Ok(Outcome::default());
    };
    if !lock.is_file() {
        return Ok(Outcome::default());
    }
    // § end nk50pnegy.d
    if let Some(sub) = writes_repo_versions(command) {
        // § nk50pnegy.c@9g3xc
        let own = if matches!(sub.as_str(), "upgrade" | "up") {
            "For your own mise tools, run it outside this repo."
        } else {
            "For your own mise tools, run it outside this repo or with `-g`."
        };
        return Err(Error::box_lines([
            format!("`mise {sub}` would change versions that live in lade.lock here."),
            String::new(),
            "Change a pin with `lade add package`, move versions with `lade update`.".to_string(),
            own.to_string(),
        ]));
    }
    let pins = walk_pins(config, saved)?;
    if pins.is_empty() {
        return Ok(Outcome::default());
    }
    // § nk50pnegy.a@emjgc
    let pins = locked_pins(&lock, &pins)?;
    let manifest = super::manifest::write(&lock, &pins)?;
    let dir = manifest
        .parent()
        .ok_or_else(|| Error::install(format!("{} has no parent", manifest.display())))?;
    let mut trusted = vec![dir.to_path_buf()];
    if let Some(existing) = std::env::var_os("MISE_TRUSTED_CONFIG_PATHS") {
        trusted.extend(std::env::split_paths(&existing));
    }
    let trusted = std::env::join_paths(trusted).map_err(|e| Error::install(e.to_string()))?;
    let mut env = HashMap::new();
    let filenames = super::manifest::config_filenames(cwd, &manifest)?;
    env.insert(
        "MISE_OVERRIDE_CONFIG_FILENAMES".to_string(),
        filenames.to_string_lossy().to_string(),
    );
    env.insert(
        "MISE_TRUSTED_CONFIG_PATHS".to_string(),
        trusted.to_string_lossy().to_string(),
    );
    // § end nk50pnegy.a
    Ok(Outcome { env })
}

#[cfg(test)]
mod tests;
