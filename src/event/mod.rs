use std::collections::HashMap;
use std::path::PathBuf;

use serde::Serialize;
use serde_json::{Value, json};

use crate::audience::Via;
use crate::config::{Audience, Config, LadeRule};

mod chain;
mod db;
mod git;
pub(crate) mod log_cmd;
pub(crate) mod pack;
#[cfg(test)]
mod tests;
mod write;

pub use chain::{ChainStatus, insert_sealed, unsigned_pack, verify as verify_chain};
pub use db::{info_for_repo, open, prune_before, query, verify_live};
pub use git::git_stamp;
pub use write::{Diary, emit, emit_if, emit_unstamped, emit_verb};

pub(crate) use db::event_from_row;

pub(crate) const EVENT_COLS: &str = "id, ts, kind, via, audience, actor, repo, git_commit,
                command, command_truncated, hydrate_ms, json(matches), json(agent),
                json(argv)";

const BUSY_MS: u64 = 250;
// A prune is run by hand and can wait for the commands writing their rows.
const SHRINK_BUSY_MS: u64 = 10_000;
const OPEN_ATTEMPTS: u32 = 20;
const OPEN_RETRY_MS: u64 = 25;

pub(crate) const EVENTS_DDL: &str = "CREATE TABLE events (
          id TEXT PRIMARY KEY,
          ts TEXT NOT NULL,
          kind TEXT NOT NULL,
          via TEXT,
          audience TEXT,
          actor TEXT,
          repo TEXT,
          git_commit TEXT,
          command TEXT NOT NULL,
          command_truncated INTEGER NOT NULL,
          hydrate_ms REAL,
          matches BLOB NOT NULL
        );
        CREATE INDEX events_ts ON events(ts);
        CREATE INDEX events_kind_ts ON events(kind, ts);
        CREATE INDEX events_repo_ts ON events(repo, ts);";

pub(crate) const EVENTS_AGENT_DDL: &str = "ALTER TABLE events ADD COLUMN agent BLOB";

pub(crate) const EVENTS_ARGV_DDL: &str = "ALTER TABLE events ADD COLUMN argv JSONB";

pub(crate) fn events_ddl() -> String {
    format!(
        "{EVENTS_DDL}{EVENTS_AGENT_DDL};{EVENTS_ARGV_DDL};{}",
        chain::EVENTS_CHAIN_DDL
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Seen,
    Access,
    Denied,
    /// A laptop serving an attached remote: connect, requests, link loss.
    Remote,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Kind::Seen => "seen",
            Kind::Access => "access",
            Kind::Denied => "denied",
            // § one bvttr6qk1.f@vvv2g
            Kind::Remote => "remote",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub id: String,
    pub ts: String,
    pub kind: String,
    pub via: Option<String>,
    pub audience: Option<String>,
    pub actor: Option<String>,
    pub repo: Option<String>,
    pub git_commit: Option<String>,
    pub command: String,
    pub command_truncated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub argv: Option<Value>,
    pub hydrate_ms: Option<f64>,
    pub matches: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<Value>,
}

#[derive(Debug, Serialize)]
pub struct LogInfo {
    pub path: PathBuf,
    /// Rows of this repo.
    pub events: i64,
    /// Rows of every repo, which `bytes` measures.
    pub total_events: i64,
    pub bytes: u64,
}

pub fn db_path() -> PathBuf {
    // Test override, same reason as LADE_CONFIG_PATH: Windows
    // SHGetKnownFolderPath ignores HOME. Production uses ProjectDirs.
    if let Ok(p) = std::env::var("LADE_EVENTS_PATH") {
        return PathBuf::from(p);
    }
    #[cfg(test)]
    if crate::test_state::uses_real_home() {
        return crate::test_state::dir().join("events.db");
    }
    let project = directories::ProjectDirs::from("com", "zifeo", "lade")
        .expect("cannot get directory for project");
    project.data_local_dir().join("events.db")
}

/// `user` is the caller's one resolution of the Lade user; resolving it again
/// here could disagree with it.
pub fn actor(user: &Option<String>) -> Option<String> {
    user.clone()
}

pub fn match_tree_from(
    rules: &[(std::path::PathBuf, String, LadeRule)],
    saved_user: &Option<String>,
) -> Value {
    // § j1mbwadzc.c@hacs1
    let mut winners = indexmap::IndexMap::<String, (PathBuf, String, String)>::new();
    for (file, pattern, rule) in rules {
        for (key, uri) in Config::public_bindings(rule, saved_user) {
            winners.insert(key, (file.clone(), pattern.clone(), uri));
        }
    }
    let mut grouped: indexmap::IndexMap<(PathBuf, String), Vec<Value>> = indexmap::IndexMap::new();
    for (key, (file, pattern, uri)) in winners {
        let family = crate::family::Family::of_uri(&uri);
        // § one ezvgtge5j.a@htx10
        let mut binding = json!({
            "key": key,
            "uri": uri,
            "family": family.token()
        });
        // § j1mbwadzc.d@hvkzp
        let implied = crate::mise::implied_package(&uri);
        let package = implied.or_else(|| {
            if family == crate::family::Family::Package && crate::mise::looks_like_spec(&uri) {
                Some(key.as_str())
            } else {
                None
            }
        });
        if let Some(package) = package {
            binding["package"] = json!(package);
            let lock = crate::mise::lock_path_in(&file);
            if let Some(slot) = crate::mise::agreed_lock_slot(&lock, package, &uri) {
                binding["version"] = json!(slot);
            }
        }
        // § end j1mbwadzc.d
        grouped.entry((file, pattern)).or_default().push(binding);
    }
    let out: Vec<Value> = grouped
        .into_iter()
        .map(|((file, pattern), bindings)| {
            json!({
                "file": file.to_string_lossy(),
                "rule": pattern,
                "bindings": bindings
            })
        })
        .collect();
    Value::Array(out)
}

/// Set `cached: true` on public bindings that came from the hub.
pub fn mark_cached(matches: &mut Value, keys: &std::collections::HashSet<String>) {
    // § cj4kjwcp7.b@jg7n2
    if keys.is_empty() {
        return;
    }
    let Some(rules) = matches.as_array_mut() else {
        return;
    };
    for rule in rules {
        let Some(bindings) = rule.get_mut("bindings").and_then(Value::as_array_mut) else {
            continue;
        };
        for binding in bindings {
            let Some(key) = binding.get("key").and_then(Value::as_str) else {
                continue;
            };
            if keys.contains(key) {
                binding["cached"] = json!(true);
            }
        }
    }
}

pub fn display_line(command: &str, argv: Option<&Value>) -> Option<String> {
    if command.is_empty() {
        return None;
    }
    match argv {
        Some(Value::Array(items)) if !items.is_empty() => {
            let rest: Vec<&str> = items.iter().filter_map(Value::as_str).collect();
            if rest.is_empty() {
                Some(command.to_string())
            } else {
                Some(format!("{} {}", command, rest.join(" ")))
            }
        }
        Some(Value::Object(map)) if !map.is_empty() => {
            Some(format!("{} {}", command, Value::Object(map.clone())))
        }
        _ => Some(command.to_string()),
    }
}

/// `prepared`: Lade applied a pin or hydrated a secret or tunnel for the command.
pub fn logged_kind(prepared: bool) -> Kind {
    // § bvttr6qk1.a@stwnp
    if prepared { Kind::Access } else { Kind::Seen }
}

pub struct Emit {
    pub kind: Kind,
    pub via: Via,
    pub audience: Audience,
    pub actor: Option<String>,
    pub cwd: PathBuf,
    pub command: String,
    pub argv: Option<Value>,
    pub hydrated: Option<HashMap<String, String>>,
    pub matches: Value,
    pub hydrate_ms: Option<f64>,
    pub agent: Option<Value>,
}
