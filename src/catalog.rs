use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::Serialize;

use crate::config::{Audience, Config};
use crate::event::Event;
use crate::family::Family;

#[derive(Debug, Serialize)]
pub struct CommandRow {
    pub command: String,
    pub count: u64,
    pub human: u64,
    pub agent: u64,
}

#[derive(Debug, Serialize)]
pub struct RuleRow {
    pub rule: String,
    pub file: String,
    pub count: u64,
    pub human: u64,
    pub agent: u64,
    pub tags: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct TtlRow {
    pub rule: String,
    pub file: String,
    pub fetches: u64,
    pub saved: u64,
    /// The whole hydrate of the saved rows, another rule's part included.
    pub saved_ms: f64,
}

#[derive(Debug, Serialize)]
pub struct MissedRow {
    pub rule: String,
    pub file: String,
    pub count: u64,
    pub example: String,
}

/// What a cache `ttl` would have saved each rule: a fetch that came within it
/// of the fetch that would have filled the cache.
pub fn ttl_savings(events: &[Event], ttl: chrono::Duration) -> Vec<TtlRow> {
    // § jaz8q7kqe.c@0t33w
    let mut ordered: Vec<&Event> = events.iter().collect();
    ordered.sort_by(|a, b| a.ts.cmp(&b.ts));
    let mut filled = HashMap::new();
    let mut map: HashMap<(&str, &str), TtlRow> = HashMap::new();
    for ev in ordered {
        let (Some(items), Ok(at)) = (
            ev.matches.as_array(),
            chrono::DateTime::parse_from_rfc3339(&ev.ts),
        ) else {
            continue;
        };
        for item in items {
            let (Some(rule), Some(file)) = (item["rule"].as_str(), item["file"].as_str()) else {
                continue;
            };
            if !fetched_a_secret(&item["bindings"]) {
                continue;
            }
            let row = map.entry((file, rule)).or_insert_with(|| TtlRow {
                rule: rule.to_string(),
                file: file.to_string(),
                fetches: 0,
                saved: 0,
                saved_ms: 0.0,
            });
            row.fetches += 1;
            match filled.entry((file, rule, &ev.repo, &ev.actor)) {
                Entry::Occupied(last) if at - *last.get() < ttl => {
                    row.saved += 1;
                    row.saved_ms += ev.hydrate_ms.unwrap_or(0.0);
                }
                entry => {
                    entry.insert_entry(at);
                }
            }
        }
    }
    // § end jaz8q7kqe.c
    let mut out: Vec<TtlRow> = map.into_values().filter(|row| row.saved > 0).collect();
    out.sort_by(|a, b| {
        b.saved_ms
            .total_cmp(&a.saved_ms)
            .then_with(|| (&a.file, &a.rule).cmp(&(&b.file, &b.rule)))
    });
    out
}

fn fetched_a_secret(bindings: &serde_json::Value) -> bool {
    bindings.as_array().is_some_and(|bindings| {
        bindings.iter().any(|binding| {
            binding["cached"] != true
                && binding["uri"].as_str().is_some_and(|uri| {
                    Family::of_uri(uri) == Family::Secret && !crate::family::is_raw_secret(uri)
                })
        })
    })
}

/// Commands no rule matched, whose line runs, further on, what a `^` rule of
/// this walk names.
pub fn missed_rules(events: &[Event], config: &Config) -> Result<Vec<MissedRow>> {
    // § jaz8q7kqe.d@k8rst
    let mut map: HashMap<(String, String), MissedRow> = HashMap::new();
    for ev in events {
        if ev.kind != "seen" || ev.matches.as_array().is_some_and(|m| !m.is_empty()) {
            continue;
        }
        let Some(line) = crate::event::display_line(&ev.command, ev.argv.as_ref()) else {
            continue;
        };
        let audience = match ev.audience.as_deref() {
            Some("agent") => Audience::Agent,
            _ => Audience::Human,
        };
        let mut found = HashSet::new();
        for command in later_commands(&line) {
            for (file, rule, _) in config.collect_for_with_pattern(command, audience)? {
                let key = (file.to_string_lossy().into_owned(), rule);
                if !key.1.starts_with('^') || !found.insert(key.clone()) {
                    continue;
                }
                map.entry(key.clone())
                    .or_insert_with(|| MissedRow {
                        rule: key.1,
                        file: key.0,
                        count: 0,
                        example: line.clone(),
                    })
                    .count += 1;
            }
        }
    }
    // § end jaz8q7kqe.d
    let mut out: Vec<MissedRow> = map.into_values().collect();
    out.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| (&a.file, &a.rule).cmp(&(&b.file, &b.rule)))
    });
    Ok(out)
}

/// The rest of `line` from each word a shell runs as a command, but the first.
/// Words, not a shell parser: a quoted `;` reads as a separator.
fn later_commands(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut runs = true;
    let mut skip = false;
    let mut before = "";
    for word in line.split_whitespace() {
        let at = word.as_ptr() as usize - line.as_ptr() as usize;
        if std::mem::take(&mut skip) {
            before = word;
            continue;
        }
        let bare = word.trim_start_matches(['\'', '"', '(', '{']);
        if (runs || before == "-c") && !bare.is_empty() {
            let assigns = bare
                .split_once('=')
                .is_some_and(|(name, _)| crate::config::is_valid_env_key(name));
            skip = bare == "timeout";
            runs =
                assigns || matches!(bare, "env" | "nohup" | "sudo" | "time" | "exec" | "timeout");
            if !runs && at > 0 {
                out.push(&line[at + word.len() - bare.len()..]);
            }
        }
        runs = runs || matches!(word, "&&" | "||" | "|" | "do" | "then") || word.ends_with(';');
        before = word;
    }
    out
}

pub fn group_commands(events: &[Event]) -> Vec<CommandRow> {
    let mut map: HashMap<String, CommandRow> = HashMap::new();
    for ev in events {
        let row = map.entry(ev.command.clone()).or_insert_with(|| CommandRow {
            command: ev.command.clone(),
            count: 0,
            human: 0,
            agent: 0,
        });
        bump(row, ev.audience.as_deref());
    }
    let mut out: Vec<CommandRow> = map.into_values().collect();
    out.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.command.cmp(&b.command))
    });
    out
}

pub fn group_rules(events: &[Event]) -> Vec<RuleRow> {
    // § jaz8q7kqe.a@3sx6d
    let mut map: HashMap<(String, String), RuleRow> = HashMap::new();
    for ev in events {
        let Some(items) = ev.matches.as_array() else {
            continue;
        };
        for item in items {
            let Some(rule) = item.get("rule").and_then(|r| r.as_str()) else {
                continue;
            };
            // § one jaz8q7kqe.b@6tqw7
            if is_catch_all(rule) {
                continue;
            }
            let file = item
                .get("file")
                .and_then(|f| f.as_str())
                .unwrap_or("")
                .to_string();
            let tags = tags_from(item.get("bindings"));
            let key = (file.clone(), rule.to_string());
            let row = map.entry(key).or_insert_with(|| RuleRow {
                rule: rule.to_string(),
                file,
                count: 0,
                human: 0,
                agent: 0,
                tags,
            });
            bump_rule(row, ev.audience.as_deref());
        }
    }
    let mut out: Vec<RuleRow> = map.into_values().collect();
    out.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.file.cmp(&b.file))
            .then_with(|| a.rule.cmp(&b.rule))
    });
    out
}

fn bump(row: &mut CommandRow, audience: Option<&str>) {
    row.count += 1;
    if audience == Some("agent") {
        row.agent += 1;
    } else {
        row.human += 1;
    }
}

fn bump_rule(row: &mut RuleRow, audience: Option<&str>) {
    row.count += 1;
    if audience == Some("agent") {
        row.agent += 1;
    } else {
        row.human += 1;
    }
}

fn is_catch_all(rule: &str) -> bool {
    rule == "." || rule == ".*"
}

fn tags_from(bindings: Option<&serde_json::Value>) -> Vec<String> {
    let mut tags = Vec::new();
    let Some(items) = bindings.and_then(|b| b.as_array()) else {
        return tags;
    };
    for binding in items {
        let Some(uri) = binding.get("uri").and_then(|u| u.as_str()) else {
            continue;
        };
        let tag = uri_tag(uri);
        if !tags.iter().any(|t| t == tag) {
            tags.push(tag.to_string());
        }
    }
    tags.sort();
    tags
}

fn uri_tag(uri: &str) -> &'static str {
    match Family::of_uri(uri) {
        Family::Tunnel => "tunnel",
        Family::Package => Family::Package.token(),
        Family::Secret
            if uri
                .split_once("://")
                .is_some_and(|(scheme, _)| scheme == "file") =>
        {
            "file"
        }
        Family::Secret => Family::Secret.token(),
    }
}

pub fn git_root(cwd: &Path) -> Option<PathBuf> {
    crate::event::git_stamp(cwd).0.map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::LadeFile;
    use crate::event::Event;
    use serde_json::json;

    fn event(command: &str, rule: Option<(&str, &str)>, audience: &str) -> Event {
        Event {
            id: "1".into(),
            ts: "2026-01-01T00:00:00.000Z".into(),
            kind: "access".into(),
            via: Some("organic".into()),
            audience: Some(audience.into()),
            actor: None,
            repo: None,
            git_commit: None,
            command: command.into(),
            command_truncated: false,
            argv: None,
            hydrate_ms: None,
            matches: match rule {
                Some((file, r)) => json!([{
                    "file": file,
                    "rule": r,
                    "bindings": [{ "key": "TOKEN", "uri": "op://v/i/f" }]
                }]),
                None => json!([]),
            },
            agent: None,
        }
    }

    #[test]
    fn group_commands_orders_by_count() {
        let events = vec![
            event("ls", None, "human"),
            event("ls", None, "agent"),
            event("git status", None, "human"),
        ];
        let rows = group_commands(&events);
        assert_eq!(rows[0].command, "ls");
        assert_eq!(rows[0].count, 2);
        assert_eq!(rows[0].human, 1);
        assert_eq!(rows[0].agent, 1);
        assert_eq!(rows[1].command, "git status");
        assert_eq!(rows[1].count, 1);
    }

    #[test]
    fn group_rules_skips_catch_all_and_unused() {
        let events = vec![
            event("ls", Some(("/proj", ".")), "human"),
            event(
                "npm run deploy",
                Some(("/proj", "^npm run deploy")),
                "human",
            ),
            event(
                "npm run deploy",
                Some(("/proj", "^npm run deploy")),
                "agent",
            ),
        ];
        let rows = group_rules(&events);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].rule, "^npm run deploy");
        assert_eq!(rows[0].file, "/proj");
        assert_eq!(rows[0].count, 2);
        assert_eq!(rows[0].human, 1);
        assert_eq!(rows[0].agent, 1);
        assert_eq!(rows[0].tags, vec!["secret"]);
    }

    #[test]
    fn a_ttl_saves_the_fetches_that_follow_within_it() {
        let at = |ts: &str, cached: bool| {
            let mut ev = event("tofu plan", Some(("/proj", "^tofu")), "agent");
            ev.ts = format!("2026-01-01T{ts}.000Z");
            ev.hydrate_ms = Some(5000.0);
            ev.matches[0]["bindings"][0]["cached"] = json!(cached);
            ev
        };
        // Newest first, as the diary returns them.
        let events = vec![
            at("11:00:00", false),
            at("10:31:00", false),
            at("10:20:00", false),
            at("10:03:00", true),
            at("10:00:00", false),
        ];
        let rows = ttl_savings(&events, chrono::Duration::minutes(30));
        assert_eq!(rows.len(), 1);
        // 10:20 is served from 10:00. 10:31 fetches again and serves 11:00.
        assert_eq!((rows[0].fetches, rows[0].saved), (4, 2));
        assert_eq!(rows[0].saved_ms, 10_000.0);
        assert!(ttl_savings(&events, chrono::Duration::minutes(5)).is_empty());
    }

    #[test]
    fn later_commands_follow_separators_and_wrappers() {
        assert_eq!(later_commands("tofu plan"), Vec::<&str>::new());
        assert_eq!(later_commands("timeout 60 tofu plan"), ["tofu plan"]);
        assert_eq!(later_commands("env A=1 tofu plan"), ["tofu plan"]);
        assert_eq!(later_commands("bash -c 'tofu plan'"), ["tofu plan'"]);
        assert_eq!(
            later_commands("ls; tofu plan && tofu apply"),
            ["tofu plan && tofu apply", "tofu apply"]
        );
        assert_eq!(later_commands("grep tofu plan"), Vec::<&str>::new());
    }

    #[test]
    fn a_missed_rule_is_anchored_and_ran_later_in_the_line() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("lade.yml"),
            "\"^tofu\":\n  A: b\n\"plan\":\n  C: d\n",
        )
        .unwrap();
        let config = LadeFile::build(dir.path().to_path_buf()).unwrap();
        let seen = |line: &str| {
            let mut ev = event(line, None, "agent");
            ev.kind = "seen".into();
            ev
        };
        let rows = missed_rules(
            &[seen("timeout 60 tofu plan"), seen("grep tofu notes")],
            &config,
        )
        .unwrap();
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!((rows[0].rule.as_str(), rows[0].count), ("^tofu", 1));
    }
}
