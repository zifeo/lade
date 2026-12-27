use anyhow::Result;
use clap::{Parser, Subcommand};
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use super::HookAgent;

pub const SETUP_AFTER_HELP: &str = "\
Examples:
  lade setup
  lade setup --harness cursor
  lade setup --unlock
";

pub const TEARDOWN_AFTER_HELP: &str = "\
Examples:
  lade teardown
  lade teardown --global
";

pub const ADD_AFTER_HELP: &str = "\
Examples:
  lade add secret --rule 'terraform .*' --key AWS_ACCESS_KEY_ID --uri op://v/i/f
  lade add package --key tofu --uri mise://aqua/opentofu/opentofu@1.8.2
  lade add tunnel --rule '^psql' --key 5432 --uri kubectl://host:6443/ctx/ns/service/db/5432
";

pub const REMOVE_AFTER_HELP: &str = "\
Examples:
  lade remove secret --key AWS_ACCESS_KEY_ID
";

pub const ON_AFTER_HELP: &str = "\
Examples:
  eval \"$(lade on)\"
";

pub const OFF_AFTER_HELP: &str = "\
Examples:
  eval \"$(lade off)\"
";

pub const UPDATE_AFTER_HELP: &str = "\
Examples:
  lade update
";

pub const UPGRADE_AFTER_HELP: &str = "\
Examples:
  lade upgrade
  lade upgrade --version 0.19.2 -y
";

pub const EVAL_AFTER_HELP: &str = "\
Examples:
  lade eval op://vault/item/field
  lade eval 'file://./secrets.json?query=.token'
  lade eval --ttl 5m op://vault/item/field
";

pub const MCP_AFTER_HELP: &str = "\
Examples:
  lade mcp -- npx -y @modelcontextprotocol/server-everything
  lade mcp https://example.com/mcp
";

pub const APPROVE_AFTER_HELP: &str = "\
Examples:
  lade approve ab12c
";

pub const USER_AFTER_HELP: &str = "\
Examples:
  lade user alice
  lade user --reset
";

pub const LOG_AFTER_HELP: &str = "\
Examples:
  lade log
  lade log --since 12h --json
  lade log prune --keep 90d
  lade log prune --hub
";

pub const USAGE_AFTER_HELP: &str = "\
Examples:
  lade usage
  lade usage --since 7d --json
  lade usage --ttl 30m
  lade usage --missed
";

/// This git repo: install locked packages, first-time pre-exec, repo
/// pre-tool. The lock is the version. `lade update` re-resolves.
/// `--unlock` ignores the lock this once.
#[derive(Parser, Debug)]
#[command(after_help = SETUP_AFTER_HELP)]
pub struct SetupCommand {
    /// Ignore the lock, resolve from yaml, rewrite, and install.
    #[clap(long, default_value_t = false)]
    pub unlock: bool,
    /// Limit pre-tool installs to these harnesses (`cursor`, `claude`,
    /// `codex`, `opencode`). Repeat for several. Skips the harness prompt.
    #[clap(long = "harness", action = clap::ArgAction::Append)]
    pub harness: Vec<HookAgent>,
}

impl SetupCommand {
    pub fn slugs(&self) -> Vec<&'static str> {
        self.harness.iter().map(|agent| agent.slug()).collect()
    }
}

/// Remove this repo's Lade pre-tool hooks and run teardown commands.
/// `--global` wipes this machine's cache. Home hooks stay.
#[derive(Parser, Debug)]
#[command(after_help = TEARDOWN_AFTER_HELP)]
pub struct TeardownCommand {
    /// Wipe this machine's Lade cache (mise isolation, env sidecars, tickets).
    /// Home hooks stay until `lade hook disable --global`.
    #[clap(long, default_value_t = false)]
    pub global: bool,
}

#[derive(Parser, Debug)]
#[command(after_help = ADD_AFTER_HELP)]
pub struct AddCommand {
    /// Family (`secret`, `package`, `tunnel`) or a package search (`ghjk`).
    #[clap(value_parser)]
    pub family: Option<String>,
    /// Search or package name after the family.
    #[clap(value_parser)]
    pub query: Option<String>,
    /// Regex rule to write. Required without a TTY, and for a harness.
    #[clap(long)]
    pub rule: Option<String>,
    /// Env or port name on that rule.
    #[clap(long)]
    pub key: Option<String>,
    /// URI to write (`op://`, `mise://`, `kubectl://`).
    #[clap(long)]
    pub uri: Option<String>,
}

#[derive(Parser, Debug)]
#[command(after_help = REMOVE_AFTER_HELP)]
pub struct RemoveCommand {
    /// Family (`secret`, `package`, `tunnel`) or the key to drop.
    #[clap(value_parser)]
    pub family: Option<String>,
    /// Key or package name after the family.
    #[clap(value_parser)]
    pub query: Option<String>,
    /// Regex rule that holds the binding.
    #[clap(long)]
    pub rule: Option<String>,
    /// Env or port name to drop.
    #[clap(long)]
    pub key: Option<String>,
}

#[derive(Parser, Debug)]
pub struct UpgradeCommand {
    /// Install this version (e.g. 1.0.0)
    #[clap(long)]
    pub version: Option<String>,

    /// Skip the version confirm
    #[clap(short, long, default_value_t = false)]
    pub yes: bool,
}

#[derive(Parser, Debug)]
pub struct EvalCommand {
    #[clap(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
    pub commands: Vec<String>,
}

// § one bjcpdnsd2.b@0hv6c
/// Default replacement format: `{}` is replaced by the variable name.
/// Produces bash self-rehydrating tokens like `${MY_VAR:-REDACTED}`.
pub const DEFAULT_MASK_FORMAT: &str = "${{}:-REDACTED}";

#[derive(Parser, Debug)]
#[command(hide = true)]
pub struct InjectCommand {
    /// Do not mask secret values in the subprocess output.
    #[clap(long, default_value_t = false)]
    pub no_mask: bool,
    /// Format used for masked values. `{}` is substituted with the variable
    /// name; omit `{}` for a static replacement (e.g. `REDACTED`).
    #[clap(long, default_value = DEFAULT_MASK_FORMAT)]
    pub mask_format: String,
    #[clap(trailing_var_arg = true, allow_hyphen_values = true)]
    pub commands: Vec<String>,
}

#[derive(Parser, Debug)]
pub struct McpCommand {
    /// Remote Streamable HTTP MCP endpoint.
    pub url: Option<String>,
    /// Local stdio MCP server command. It must follow `--`.
    #[arg(last = true, allow_hyphen_values = true)]
    pub argv: Vec<OsString>,
}

#[derive(Parser, Debug)]
#[command(after_help = "\
Examples:
  lade status
  lade status --json
  lade ttl
")]
pub struct StatusCommand {
    /// Check all supported secret providers, not only those referenced in lade.yaml.
    #[clap(long, default_value_t = false)]
    pub all: bool,
    /// Emit a machine-readable JSON report to stdout instead of human text.
    #[clap(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Parser, Debug)]
pub struct BenchCommand {
    /// Emit a machine-readable JSON report to stdout instead of human text.
    #[clap(long, default_value_t = false)]
    pub json: bool,
    /// Per-rule hydrate cap, for example `5s` or `500ms`.
    #[clap(long, default_value = "5s", value_parser = parse_timeout)]
    pub timeout: Duration,
}

pub fn parse_timeout(raw: &str) -> Result<Duration, String> {
    let raw = raw.trim();
    let (number, unit) = if let Some(number) = raw.strip_suffix("ms") {
        (number, "ms")
    } else if let Some(number) = raw.strip_suffix('s') {
        (number, "s")
    } else if let Some(number) = raw.strip_suffix('m') {
        (number, "m")
    } else {
        return Err("use a duration like 5s, 500ms, or 2m".to_string());
    };
    let amount: u64 = number
        .trim()
        .parse()
        .map_err(|_| format!("invalid duration '{raw}'"))?;
    let timeout = match unit {
        "ms" => Duration::from_millis(amount),
        "s" => Duration::from_secs(amount),
        "m" => Duration::from_secs(amount.saturating_mul(60)),
        _ => unreachable!("unit is one of ms, s, m"),
    };
    if timeout.is_zero() {
        return Err("timeout must be greater than 0".to_string());
    }
    Ok(timeout)
}

pub const DURATION_HELP: &str = "Ns | Nm | Nh | Nd | Nw | Nmonth. m is minutes. month is calendar months. Examples: 30m, 2h, 7d, 1month.";

#[derive(Parser, Debug)]
pub struct LogCommand {
    /// Start of the window. Default `90d` unless `--limit` is set alone.
    #[clap(long, help = DURATION_HELP, global = true)]
    pub since: Option<String>,
    /// End of the window, as a duration back from now.
    #[clap(long, help = DURATION_HELP, global = true)]
    pub until: Option<String>,
    /// Max rows, newest first. Extra cap, combinable with `--since` / `--until`.
    #[clap(long, global = true)]
    pub limit: Option<usize>,
    /// `all`, `human`, or `agent`.
    #[clap(long, default_value = "all", global = true)]
    pub audience: String,
    /// `all`, `seen`, `access`, `denied`, or `remote`.
    #[clap(long, default_value = "all", global = true)]
    pub kind: String,
    /// `command` aggregates by stored command text, most frequent first.
    #[clap(long, global = true)]
    pub group: Option<String>,
    /// Emit stored fields as JSON.
    #[clap(long, default_value_t = false, global = true)]
    pub json: bool,
    /// Drop the git-root filter and read the whole diary.
    #[clap(long, default_value_t = false, conflicts_with = "path", global = true)]
    pub all: bool,
    /// Same as `--all`. Widens prune past this repo.
    #[clap(long, default_value_t = false, conflicts_with = "path", global = true)]
    pub global: bool,
    /// Scope to the git root of this path. Worktrees count.
    #[clap(long, conflicts_with = "all", global = true)]
    pub path: Option<PathBuf>,
    /// Pack file, directory of packs, or `local` for the live diary.
    #[clap(long, action = clap::ArgAction::Append, global = true)]
    pub source: Vec<String>,
    #[clap(subcommand)]
    pub action: Option<LogAction>,
}

#[derive(Subcommand, Debug)]
pub enum LogAction {
    /// Delete diary rows older than `--keep`, and/or forget the secret cache.
    Prune {
        /// Keep this window. Ns | Nm | Nh | Nd | Nw | Nmonth.
        #[clap(long, help = DURATION_HELP)]
        keep: Option<String>,
        /// Alias of `lade ttl forget`. Stops this binary's hub. Combinable with `--keep`.
        #[clap(long)]
        hub: bool,
    },
    /// Write a gzipped SQLite snapshot of the diary window.
    Share {
        /// Output path. Default is `lade-$FROM-$TO.tar.gz` in cwd.
        #[clap(short, long)]
        output: Option<PathBuf>,
    },
    /// Check the diary hash chain.
    Verify,
}

pub const TTL_AFTER_HELP: &str = "\
Examples:
  lade ttl
  lade ttl --global
  lade ttl list --json
  lade ttl set 2h
  lade ttl unset
  lade ttl forget
  lade ttl forget AWS_ACCESS_KEY_ID
  lade ttl forget 15432

Names only. Never values. This binary's hub only.
`lade ttl` lists this cwd and related paths, then the hub's tunnels.
`--global` lists every row.
`lade ttl set` marks this cwd on the hub. Ancestors and children share it.
Secrets and tunnels of matching rules keep that long. `unset` clears this cwd.
Secrets stay in RAM 5m, shell ones only with ttl. Tunnels stop with their
command unless the rule or a window sets ttl. `forget` drops them now.
`lade log prune --hub` is an alias of `lade ttl forget`.
Loader marks: (c) cached, (o) overridden, (u) unset. See docs/cli.md.
";

/// This binary's hub: cached secrets and tunnels. Names only.
#[derive(Parser, Debug)]
#[command(after_help = TTL_AFTER_HELP)]
pub struct TtlCommand {
    /// Emit the listing as JSON.
    #[clap(long, default_value_t = false, global = true)]
    pub json: bool,
    /// List every row on this hub, not only this cwd.
    #[clap(long, default_value_t = false, global = true)]
    pub global: bool,
    #[command(subcommand)]
    pub action: Option<TtlAction>,
}

#[derive(Subcommand, Debug)]
pub enum TtlAction {
    /// List cached key names, cwd, yaml path, ttl left, then tunnels.
    List,
    /// Forget all keys and tunnels, or the named ones. Does not spawn.
    Forget {
        /// Binding names to drop: secret names or tunnel keys. Empty forgets
        /// everything and stops the hub.
        names: Vec<String>,
    },
    /// Mark this cwd's hub window. Ancestors and children share it. `off` or up to 24h.
    Set {
        /// `off` or a window up to 24h (`5m`, `2h`).
        #[arg(required_unless_present = "help")]
        ttl: Option<String>,
    },
    /// Clear this cwd's hub window.
    Unset,
}

#[derive(Parser, Debug)]
pub struct UsageCommand {
    /// Start of the window. Default `90d` unless `--limit` is set alone.
    #[clap(long, help = DURATION_HELP)]
    pub since: Option<String>,
    /// End of the window, as a duration back from now.
    #[clap(long, help = DURATION_HELP)]
    pub until: Option<String>,
    /// Max rule rows, most frequent first. Extra cap, combinable with `--since` / `--until`.
    #[clap(long)]
    pub limit: Option<usize>,
    /// `all`, `human`, or `agent`.
    #[clap(long, default_value = "all")]
    pub audience: String,
    /// Emit matched rules as JSON.
    #[clap(long, default_value_t = false)]
    pub json: bool,
    /// Drop the git-root filter and read the whole diary.
    #[clap(long, default_value_t = false, conflicts_with = "path")]
    pub all: bool,
    /// Same as `--all`.
    #[clap(long, default_value_t = false, conflicts_with = "path")]
    pub global: bool,
    /// Scope to the git root of this path. Worktrees count.
    #[clap(long, conflicts_with = "all")]
    pub path: Option<PathBuf>,
    /// Pack file, directory of packs, or `local` for the live diary.
    #[clap(long, action = clap::ArgAction::Append)]
    pub source: Vec<String>,
    /// List what a cache `ttl:` of this duration, such as `30m`, would have saved per rule.
    #[clap(long, conflicts_with = "missed")]
    pub ttl: Option<String>,
    /// List the commands an anchored rule of this directory (`^tofu`) missed
    /// because its tool came later in the line, as in `timeout 60 tofu plan`.
    #[clap(long, conflicts_with_all = ["all", "global", "path", "source"])]
    pub missed: bool,
}

/// Link a remote machine to this laptop's providers.
#[derive(Parser, Debug)]
#[command(after_help = CONNECT_AFTER_HELP)]
pub struct ConnectCommand {
    /// The directory on the remote whose lade.yaml walk to resolve here,
    /// relative to the remote home or `~/…` (quote it). Run once per
    /// directory: every run over the same transport shares one link.
    #[arg(required_unless_present = "help")]
    pub path: Option<String>,
    /// `ssh …` or `tsh ssh …`, written out.
    #[arg(last = true, required_unless_present = "help")]
    pub transport: Vec<String>,
}

pub const CONNECT_AFTER_HELP: &str = "\
Examples:
  lade connect src/app -- ssh -J bastion me@build-01
  lade connect src/other -- ssh -J bastion me@build-01
  lade connect src/app -- tsh ssh me@build-02
  lade detach -- ssh -J bastion me@build-01

Shows the remote lade.yaml walk at that path, resolves it here with this laptop's providers and caches it.
The laptop hub keeps one link per transport. On the remote: exit 4, link down; exit 5, a ref the laptop did not resolve; exit 6, a walk no lade connect resolved.
";

/// End attached mode: on the laptop with the transport, on the remote bare.
#[derive(Parser, Debug)]
pub struct DetachCommand {
    /// The transport `lade connect` ran, on the laptop. Empty on the remote.
    #[arg(last = true)]
    pub transport: Vec<String>,
}

/// Serve this machine's commands through a laptop. Run by `lade connect`.
#[derive(Parser, Debug)]
pub struct AttachCommand {
    #[arg(long)]
    pub laptop: String,
    #[arg(long)]
    pub transport: String,
    /// Run by the laptop hub after a drop: gives way to a live link and to
    /// a `lade detach` run here meanwhile.
    #[arg(long)]
    pub resume: bool,
}

#[derive(Parser, Debug)]
pub struct LinkedTunnelCommand {
    #[arg(long)]
    pub uri: String,
    #[arg(long)]
    pub walk: String,
    #[arg(long)]
    pub listen: std::path::PathBuf,
}

#[derive(Parser, Debug)]
pub struct RemoteFilesCommand {
    pub path: String,
}
