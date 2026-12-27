//! What `0p` does otherwise than `op`: no account, values as stored, and its
//! failures on stdout.

use std::collections::{BTreeSet, HashMap};

use anyhow::{Result, anyhow, bail};
use log::debug;

use crate::{Hydration, providers::run_cli_stdin};

/// `0p` holds its installation for one process at a time, and one hydrate can
/// make several calls: one per directory, and one per layer of `${NAME}`.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Refuses here what `0p` answers with "invalid command input", which names no
/// reference among the many of one call.
pub(super) fn check_ref(value: &str) -> Result<()> {
    // § dtm8bv40t.e@2t2tr
    let path = value.strip_prefix("0p://").unwrap_or_default();
    let names = path.split_once('?').map_or(path, |(names, _)| names);
    let parts: Vec<&str> = names.split('/').collect();
    let named = |part: &&str| {
        !part.is_empty()
            && part.trim() == *part
            && part
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '))
    };
    if !matches!(parts.len(), 3 | 4) || !parts.iter().all(named) || value.contains(['{', '}', '\n'])
    {
        bail!(
            "a ZeroPassword reference is 0p://VAULT/ITEM/[SECTION/]FIELD, with letters, digits, spaces and - _ . in each name: {value}"
        );
    }
    // § end dtm8bv40t.e
    Ok(())
}

/// What stands between two values in the answer. Drawn for each call, so that
/// no stored value can hold it.
fn separator() -> Result<String> {
    let mut drawn = [0u8; 16];
    std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom")?, &mut drawn)?;
    Ok(format!("\n{:032x}\n", u128::from_be_bytes(drawn)))
}

/// `0p` reports a failure on stdout. Only the message of its report is
/// repeated: anything else there could hold a value.
fn failure(output: &std::process::Output) -> anyhow::Error {
    let report: Option<serde_json::Value> = serde_json::from_slice(&output.stdout).ok();
    let message = report
        .as_ref()
        .and_then(|report| report.pointer("/detail/message")?.as_str());
    match message {
        Some("explicit consent is required") => anyhow!(
            "ZeroPassword error: 0p asks for its passphrase on a terminal, and there is none here. \
             Run the command in a terminal, or set ZEROPASSWORD_SERVICE_ACCOUNT on a job or a server."
        ),
        Some(message) => anyhow!("ZeroPassword error: {message}"),
        None => anyhow!("ZeroPassword error: 0p inject failed ({})", output.status),
    }
}

pub(super) async fn inject(
    refs: &BTreeSet<String>,
    extra_env: &HashMap<String, String>,
    name: &str,
    install_url: &str,
) -> Result<Hydration> {
    let separator = separator()?;
    // Braces end a reference whose last name holds a space.
    let template = refs
        .iter()
        .map(|reference| format!("{{{{ {reference} }}}}"))
        .collect::<Vec<_>>()
        .join(&separator);
    // The passphrase is typed on the terminal, which `0p` opens itself:
    // Lade holds stdin for the template and never sees it.
    // § dtm8bv40t.b@6d7yq
    let cmd = [
        "0p",
        "--format",
        "json",
        "inject",
        "--stdout",
        "--no-warning",
    ];
    debug!("Lade run: {}", cmd.join(" "));
    let _turn = ONE_AT_A_TIME.lock().await;
    let output = run_cli_stdin(&cmd, &template, extra_env, name, install_url, None).await?;
    // § end dtm8bv40t.b
    // § dtm8bv40t.c@qj3v9
    if !output.status.success() {
        return Err(failure(&output));
    }
    let answer = String::from_utf8(output.stdout)
        .map_err(|_| anyhow!("ZeroPassword error: a value is not text"))?;
    let values: Vec<&str> = answer.split(separator.as_str()).collect();
    if values.len() != refs.len() {
        bail!(
            "ZeroPassword error: 0p returned {} values for {} references",
            values.len(),
            refs.len()
        );
    }
    Ok(refs
        .iter()
        .cloned()
        .zip(values.into_iter().map(str::to_string))
        .collect())
    // § end dtm8bv40t.c
}

#[cfg(test)]
mod tests;
