<silcrow notes="docs/decisions/**/*.md" default-branch="main" code="**/*" docs="" tests="conventions" test-markers="error" note-words="error:3000" scheme="26 md=25 rust=27 js=27 python=27 html=25 css=25 hcl=25 helm=28 cedar=25 dockerfile=25 prisma=25 jsonc=25 sql=29 fallback=25">
This repo follows [Silcrow](https://github.com/zifeo/silcrow).
Decisions: the notes the `notes` list matches, `docs/decisions/**/*.md` by default. Before any change, run `silcrow agent` and follow its output.
Engineering principles:
- Locality: keep behavior, data, and decisions close to where they are used, and fix a shared defect once at its source.
- Explicitness: make inputs, outputs, dependencies, and failure modes visible.
- Economy: use the smallest mechanism that completely solves the problem, reusing existing code before adding any, and finish every caller, test, and fixture it touches.
- Stability: preserve observable behavior, including error handling and validation, across refactors unless a law changes it.
- Decisions: state each law as a business decision, in plain and abstract words a person can reason about and steer behavior with, never as a restatement of the code, and leave out any value or detail with no reason behind it.
- Verifiability: prefer deterministic behavior that can be checked directly, leave a test for new non-trivial logic, and name what was skipped or left unchecked.
- Order: make it work, then make it right, then make it fast only when a measured need or a law demands it.
</silcrow>

# AGENTS.md

Conventions for AI agents contributing to **lade** (a Rust CLI). For *using*
lade with coding agents and CI, see the README — this file is about working on
the codebase itself.

## Build & test

Stay in the Cursor sandbox for `cargo` / `clippy` / tests. Do not
request `all` because of sccache. `enableSharedBuildCache` remaps
Cargo dirs. It does not cover the sccache daemon. Seatbelt denies
AF_UNIX / 127.0.0.1, so `.cargo/sccache-wrapper` skips sccache when
`CURSOR_SANDBOX` is set. `all` is not a compile workaround.

Run these before proposing changes; they must all pass:

```bash
cargo build --workspace --locked
cargo test --workspace --locked
cargo clippy --all-targets -- -D warnings
shellcheck installer.sh
bash tests/installer_test.sh
```

Git hooks and the CI lint run through `hk` (hk.pkl; `hk install` once
per clone, `hk check --all` to check by hand). hk is a pinned tool in
lade.yml, installed by `lade setup` like every CLI the repo wraps.
PR titles follow the conventional regex in
`.github/pr-title-checker-config.json`, PR bodies the template in
`.github/PULL_REQUEST_TEMPLATE.md`: three blocks under two headings, a
motivation lead, What changed, and How to test with open boxes the
reviewer ticks. The user reviews the body before every push.

Tests share one mise cache, `target/mise-cache` (`.cargo/config.toml`).
The first run downloads the CLIs some tests pin (kubectl, vault); later
runs reuse them. CI persists it with `actions/cache`.

Tests never write to the developer's real Lade or mise state. Every
process a test spawns gets a temp `HOME`, or the matching `LADE_*` and
`MISE_DATA_DIR` dirs. `env -i` without `HOME` falls back to the real
one: the vault test did, rewrote `~/.local/share/mise/shims`, and broke
every agent shell. `docker-tests` is a default feature, so a plain
`cargo test` runs it. CI fails a test job that touched `$HOME`
(`scripts/home-canary.sh`).

The `age-plugin-lade` post-quantum tests run `age`, `age-keygen`, and
`age-plugin-pq` from age 1.3.2 (pinned in `lade.yml`). Homebrew's `age`
has no `age-plugin-pq`.

## House rules

- **stderr: `MessageBox` for attention, `Report` for command results** —
  never `eprintln!` from command code. Box errors, warnings, disclaimers,
  pre-exec failures, and a new Lade release. `lade setup` / `lade update`
  success is a `Report` (bold headings, no border). See
  `.cursor/rules/message-box.mdc`. Prompts on stdin stay gated on `UiMode`.
  The run-anyway question and pauses need a human at a terminal
  (`Keys::enter`, `stderr_is_terminal`), never `UiMode`. Nothing suppresses
  a `MessageBox`.
- Never rely on default values; be explicit. Prefer the simplest solution that
  compiles. Comment only non-obvious intent, not what the code does.
- Keep documented exit codes (`src/exit_codes.rs`) stable across minor
  versions. `lade status --json` keeps `version`, `global_config`, `hooks`,
  `project_config`, and `ok`; the `hooks` object is `preexec` plus `pretool`.
  `age_plugin` is extra (`present`, `path`). `mise`, `log`, and `hub` are extra.
  Spoken stderr, README, and clap say pre-exec / pre-tool. JSON stays
  `preexec` / `pretool`. `--global` and JSON `global` stay.
- User-facing copy for Cursor/Claude/Codex/OpenCode says **harness**,
  not agent. CLI: `--harness`. JSON diary field `agent` is hook metadata.
  Spoken **pre-exec** / **pre-tool** map to JSON `preexec` / `pretool`.
- **`lade status` latest**: the hub runs the GitHub check (at most daily,
  hourly after a failure, started by a human shell command that uses the hub) and keeps the tag in
  RAM, one ledger per Lade
  binary. `config.json` holds only `user` and `max_cache` (kept raw, so a
  bad value never stops `user` from loading), and unknown keys are written
  back for older binaries. Status reads the ledger without starting a hub. A
  failed fetch keeps the last known tag; print when we last tried (`tried
  today at 14:25`, `tried yesterday at 09:05`). Do not print `not checked
  recently` when a check was attempted. `version` in `--json` includes
  `latest`, `last_check`, `update_available`, and `check_error`.
- **Shell notices**: from `lade set`, only for a human at a terminal, and
  never a hub call of their own: a plain command stays off the hub. A
  command that uses the hub (secrets, tunnels, disclaimers, pinned tools)
  asks for the hourly slot in its first `PutT`. The slot covers a new
  release and every harness's pre-tool hooks. Starting a harness
  (`opencode`, `claude`, `codex`, `cursor-agent`, `agent`) checks that
  harness's hooks every time, without the hub (`pretool/install/health.rs`).
- **Fake samples stay fake:** docs, README, clap examples, tests, and
  fixtures never use a real customer name, a real home path, or a real
  repo path. Use `~/src/app`, `/Users/me`, `acme`. No `claryo`, `dahu`,
  `$HOME/...`, or a teammate path. No TELEPORT fixtures. No PII.

## Project layout

- `src/` — CLI crate. `command/` is the clap verb entry points.
  Thematic engines: `pretool/` (`lade hook` preToolUse / MCP verb
  handler plus `lade hook enable [--global]` into
  Cursor/Claude/Codex/OpenCode configs), `preexec/` (shell wrap),
  `wrap/` (inject + PTY exec + masking), `mcp/`, `mise/` (command-scoped
  pins via lade.lock / mise.lock and `$MISE_INSTALLS_DIR`), `network/`
  (acquire and process groups), `event/` (diary, `log`, `usage`, packs),
  `config/`, `audience.rs`, `prompt.rs`, `message_box/`.
- `crates/lade-sdk` — providers: vault hydrate, network URI parse, tunnel
  command builders, CLI version tables. MCP HTTP byte bridge.
- `crates/age-plugin-lade` — C2SP `age-plugin-lade` binary. Execs
  `lade eval` for hydrate. Not compiled into the `lade` binary.
- `tests/` — Rust integration tests + `installer_test.sh`.
- `scripts/`, `examples/tape/` — shell-hook fixtures and README demo tapes.
- `installer.sh`, `action.yml`, `Dockerfile`,
  `.github/workflows/` — install & CI surface.
