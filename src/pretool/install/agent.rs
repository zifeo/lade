use std::path::{Path, PathBuf};

use super::opencode::instantiate_plugin;
use super::write::Scope;

// § mqnfssecp.c@wgmxb
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Agent {
    Cursor,
    Claude,
    Codex,
    OpenCode,
}

pub(super) const AGENTS: [Agent; 4] = [Agent::Cursor, Agent::Claude, Agent::Codex, Agent::OpenCode];
// § end mqnfssecp.c

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn codex_home(home: &Path) -> PathBuf {
    let env = env_path("CODEX_HOME");
    // A unit test passes its own temp home, and the CODEX_HOME it inherited
    // from a harness is the developer's real Codex config: an inherited one
    // once took a test's invalid `hooks.json`. In a test, only a Codex home
    // inside the test's home counts.
    #[cfg(test)]
    let env = env.filter(|path| path.starts_with(home));
    env.unwrap_or_else(|| home.join(".codex"))
}

impl Agent {
    pub(super) fn name(self) -> &'static str {
        match self {
            Agent::Cursor => "Cursor",
            Agent::Claude => "Claude Code",
            Agent::Codex => "Codex",
            Agent::OpenCode => "OpenCode",
        }
    }

    pub(super) fn slug(self) -> &'static str {
        match self {
            Agent::Cursor => "cursor",
            Agent::Claude => "claude",
            Agent::Codex => "codex",
            Agent::OpenCode => "opencode",
        }
    }

    pub(super) fn from_slug(slug: &str) -> Option<Self> {
        // § mqnfssecp.c@hsgdm
        match slug {
            "cursor" => Some(Agent::Cursor),
            "claude" => Some(Agent::Claude),
            "codex" => Some(Agent::Codex),
            "opencode" => Some(Agent::OpenCode),
            _ => None,
        }
    }

    /// The harness a shell command line starts, by its program name.
    pub(super) fn launched_by(command: &str) -> Option<Self> {
        // § mqnfssecp.c@mbw07
        let program = command.split_whitespace().next()?;
        match Path::new(program).file_name()?.to_str()? {
            // Cursor's installer links `agent` to `cursor-agent`.
            "cursor-agent" | "agent" => Some(Agent::Cursor),
            "claude" => Some(Agent::Claude),
            "codex" => Some(Agent::Codex),
            "opencode" => Some(Agent::OpenCode),
            _ => None,
        }
    }

    pub(super) fn config_path(self, home: &Path) -> PathBuf {
        match self {
            Agent::Cursor => home.join(".cursor").join("hooks.json"),
            Agent::Claude => home.join(".claude").join("settings.json"),
            Agent::Codex => codex_home(home).join("hooks.json"),
            Agent::OpenCode => home
                .join(".config")
                .join("opencode")
                .join("plugins")
                .join("lade-pretool.js"),
        }
    }

    pub(super) fn home_dir(self, home: &Path) -> PathBuf {
        match self {
            Agent::Cursor => home.join(".cursor"),
            Agent::Claude => home.join(".claude"),
            Agent::Codex => codex_home(home),
            Agent::OpenCode => home.join(".config").join("opencode"),
        }
    }

    /// Repo file this binary serves. Claude's lives in this crate: a repo's
    /// hook goes in its untracked `settings.local.json`.
    pub(super) fn snapshot(self) -> &'static str {
        match self {
            Agent::Cursor => include_str!("../../../.cursor/hooks.json"),
            Agent::Claude => include_str!("claude.json"),
            Agent::Codex => include_str!("../../../.codex/hooks.json"),
            Agent::OpenCode => include_str!("../../../.opencode/plugins/lade-pretool.js"),
        }
    }

    /// The hook file of `scope` with this command.
    pub(super) fn instantiate(self, scope: Scope, command: &str) -> String {
        match (self, scope) {
            (Agent::OpenCode, _) => instantiate_plugin(self.snapshot(), command),
            (Agent::Cursor, Scope::User) => {
                // § ck03z9rny.a@pg6n5
                instantiate_json(self.snapshot(), self.slug(), command).replace(CURSOR_REQUIRED, "")
            }
            _ => instantiate_json(self.snapshot(), self.slug(), command),
        }
    }

    /// Claude-compat `hooks.json` left by an older install. Native OpenCode
    /// ignores it; uninstall still strips our entry.
    pub(super) fn legacy_json_path(self, home: &Path) -> Option<PathBuf> {
        match self {
            Agent::OpenCode => Some(home.join(".config").join("opencode").join("hooks.json")),
            _ => None,
        }
    }
}

/// The repo's Cursor hook blocks the tool call when Lade cannot run. The home
/// hook drops it, so a machine without Lade leaves the failure to Cursor.
const CURSOR_REQUIRED: &str = ",\n        \"failClosed\": true";

fn instantiate_json(snapshot: &str, slug: &str, command: &str) -> String {
    snapshot.replace(
        &format!("\"lade hook --harness {slug}\""),
        &format!("\"{command}\""),
    )
}
