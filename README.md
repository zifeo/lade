# Lade

![Crates.io](https://img.shields.io/crates/v/lade)

Temporary access to secrets and private networks for one command, then gone. Same wrap for humans and harnesses. See which access was used.

A command needs secrets or a private network. That access should exist for the process, then disappear. One `lade.yaml`. Three families: secret, tunnel, package. Install, `lade setup`, type the command.

<p align="center">
  <img src="./examples/tape/main.gif" alt="Demo" />
</p>

Lade on [Fish](https://fishshell.com), [Bash](https://www.gnu.org/software/bash/), or [Zsh](https://zsh.sourceforge.io). macOS and Linux. [Cursor](https://cursor.com), [Claude Code](https://code.claude.com), [Codex](https://developers.openai.com/codex), and [OpenCode](https://opencode.ai).

## Getting started

```bash
curl -fsSL https://raw.githubusercontent.com/zifeo/lade/main/installer.sh | bash
cd your-repo
lade setup
```

Setup installs a **shell hook** (pre-exec) once, in your profile, so every command you type can match. The rest stays in the repo: pre-tool hooks for Cursor, Claude Code, Codex, and OpenCode harnesses, and the lock for pinned packages. The wrap is yours. The access is this repo's.

Humans use the shell hook (pre-exec). Harnesses use pre-tool hooks in the repo. Same `lade.yaml`, same resolve.

You do not prefix the command. Without a wrap: `lade -- tofu apply`.

`lade on` / `lade off` pause pre-exec in this shell. `lade hook enable --shell` installs pre-exec in this shell's profile. `lade teardown` removes this repo's pre-tool hooks and runs `?teardown=` commands. The shell hook stays.

Or from GitHub:

```bash
cargo install --git https://github.com/zifeo/lade --locked
# macOS: the secret cache needs hardened runtime (ad hoc, no Apple account).
codesign --force --sign - --options runtime "$(command -v lade)"
```

## Patterns

<table>
<tr>
<td width="50%">

**pre-exec.** Run commands normally. Lade injects access only when the command matches `lade.yaml`.

</td>
<td width="50%">

![pre-exec](./examples/tape/hooks.gif)

</td>
</tr>
<tr>
<td width="50%">

**Provider resolution.** Match commands and load values from vaults, files, or inline config only when needed.

</td>
<td width="50%">

![Provider resolution](./examples/tape/resolution.gif)

</td>
</tr>
<tr>
<td width="50%">

**In-memory cache.** A second match reads the hub. Progress tags `(c)`. `lade ttl` lists names. `lade ttl forget` drops RAM.

</td>
<td width="50%">

![In-memory cache](./examples/tape/cache.gif)

</td>
</tr>
<tr>
<td width="50%">

**Private networks.** Open a local forward only while the command runs, then close it automatically.

</td>
<td width="50%">

![Private network](./examples/tape/network.gif)

</td>
</tr>
<tr>
<td width="50%">

**Secrets as files.** Write temporary config files for commands that expect credentials on disk.

</td>
<td width="50%">

![Secrets as files](./examples/tape/file-output.gif)

</td>
</tr>
<tr>
<td width="50%">

**One command.** Use `lade -- tofu apply` in scripts, CI, or shells without hooks.

</td>
<td width="50%">

![One command](./examples/tape/inject.gif)

</td>
</tr>
<tr>
<td width="50%">

**Human approval.** A `disclaimer` withholds access until you review it and run `lade approve <code>`.

</td>
<td width="50%">

![Human approval](./examples/tape/disclaimer.gif)

</td>
</tr>
<tr>
<td width="50%">

**Intermediate bindings.** `.NAME` builds another value of the same command and is not exported.

</td>
<td width="50%">

![Intermediate bindings](./examples/tape/intermediate.gif)

</td>
</tr>
</table>

More: [examples/tape/](examples/tape/).

## Config

A `lade.yaml` (or `lade.yml`) at the folder that owns the command. Lade walks from the current directory up to `$HOME`. The nearest file wins on a key. The parent is the default.

The file may pin the required Lade range with an empty YAML key (`: >=0.18.0`). An empty command regex is not a rule. Use `.` to match every command. Edit `:` by hand when the repo needs a Lade that is new enough. There is no pin command. `lade upgrade` still runs if this binary is too old.

```yaml
: >=0.18.0

"^tofu":
  TF_VAR_api_key: op://DOMAIN/VAULT/ITEM/FIELD
```

```bash
tofu apply
```

## Families

| Family | What |
| --- | --- |
| `secret` | A value for the command (`op://`, `file://`, raw, …). Lands in the process env |
| `tunnel` | A local forward for the process (`kubectl://`, `tsh://`, …) |
| `package` | A pinned CLI or setup package (`mise://`, `apm://`, `skills://`) |

`lade add secret` / `lade add tunnel` / `lade add package` write the nearest yaml, then run `lade setup`. `lade remove` drops a binding and does not run setup. Both edit only the binding's lines and keep your comments and formatting.

Family aliases (CLI only): `env` → `secret`; `net` / `network` / `fwd` → `tunnel`; `pkg` / `cli` / `tool` / `apm` / `skill` → `package`.

### Secret

A vault, a file, a shell snippet, or a raw string. In a wrap (`lade -- cmd`, pre-tool), provider-resolved values are masked unless `--no-mask`. Pre-exec runs the command in your shell: its output is not masked. Raw is **not** a vault secret. It is a value you put in the yaml. `lade add` warns once. A wrap does not. It still lives in this family because it becomes an env var.

```yaml
"^psql":
  DB_USER: op://my.1password.com/eng/postgres/username
  DATABASE_URL: postgres://${DB_USER}@127.0.0.1:${DB_PORT}/app
```

| Provider | URI | Notes |
| --- | --- | --- |
| 1Password | `op://DOMAIN/VAULT/ITEM/FIELD` | Optional section. 1Password CLI. |
| ZeroPassword | `0p://VAULT/ITEM/FIELD` | Same shape as `op://`, without a domain. Optional section. The `0p` on your `PATH`. |
| Infisical | `infisical://DOMAIN/PROJECT_ID/ENV_NAME/SECRET_NAME` | Nested folders. Infisical CLI. |
| Doppler | `doppler://DOMAIN/PROJECT_NAME/ENV_NAME/SECRET_NAME` | Doppler CLI. |
| Vault | `vault://DOMAIN/MOUNT/KEY/FIELD` | KV v2. `VAULT_TOKEN` or `~/.vault-token`. Setup locks the Vault CLI. |
| Passbolt | `passbolt://DOMAIN/RESOURCE_ID/FIELD` | Passbolt CLI. |
| Bitwarden | `bw://ITEM/FIELD` | `BW_SESSION` after `bw unlock`. |
| AWS Secrets Manager | `awssm://REGION/NAME` | Optional `?query=`, `?version=`. |
| Azure Key Vault | `azurekv://VAULT/NAME` | Optional `?query=`. |
| GCP Secret Manager | `gcpsm://PROJECT/NAME` | Optional `?query=`, `?location=`. |
| age | `age://CIPHERTEXT` | `?plugin=`, `?identity=`. |
| SOPS | `sops://PATH?query=.field` | `?plugin=` remaps env into the SOPS child. |
| File | `file://PATH?query=.fields[0].field` | `?query=` required, else the command fails. `!file://...` keeps the text raw. INI, JSON, YAML, TOML. |
| Shell | `sh://gcloud auth print-access-token` | Also `bash://`, `zsh://`, `fish://`. |
| vals | `ref+BACKEND://PATH#/KEY` | Any [vals](https://github.com/helmfile/vals) backend (`awsssm`, `tfstate`, `k8s`, …), written as vals writes it. vals CLI, on the remote itself when attached. Auth is the backend SDK's: env vars, profiles, token files. |
| Raw | `"visible-in-the-yaml"` | Not a secret. An unknown scheme, like `https://`, is raw. `!` forces raw, `!!` keeps a leading `!`. |

Every provider answers within **10 seconds**, or the command stops with an error naming it. A locked or logged-out vault fails fast. 1Password, ZeroPassword, age, and SOPS get **30 seconds**: they can wait on Touch ID or a hardware key touch. `lade status` lists each timeout. At a terminal, a provider CLI gets the keyboard while it runs, so it can ask (`bw unlock`, an MFA code, the 1Password account password, `sh://read`). A tunnel cannot: it runs in the hub, away from any terminal. Nor can an age plugin: the age library starts it, and an `age://?plugin=` identity that asks for a PIN fails with the plugin's error.

Every value a provider resolves (vault, 1Password, file, sops, age, cloud) stays in RAM for **5 minutes** after the first hydrate, so a Touch ID or key touch is not asked again in that time. Set `ttl:` on that rule's `.` to turn it off or raise it, up to **24 hours**. Shell URIs stay off unless that body sets `ttl:`. Raw and packages never cache. Tunnels have no default: see [Tunnel](#tunnel). `lade ttl set 2h` marks this cwd on the hub. Ancestors and children share it. `ttl: off` on the body still wins. `lade ttl unset` clears this cwd. `lade ttl` lists cached names and tunnels. `lade ttl forget` drops the RAM and stops the tunnels now.

`max_cache` in `config.json` caps every secret and tunnel ttl, and every window, for this user: `"1h"`, or `"0"` to turn the cache off. The hub watches the file. Any change, up or down, drops every cached secret and stops every tunnel no command holds, so a raised cap never extends what is already there. Durations go up to 24h. An invalid value, longer ones included, turns the cache off, and `lade status` says so.

```json
{ "max_cache": "1h" }
```

```yaml
"^psql":
  .:
    ttl: 1h
  DB_USER: op://my.1password.com/eng/postgres/username

"^curl":
  .:
    ttl: off
  API_TOKEN: op://DOMAIN/VAULT/ITEM/FIELD
```

`lade eval <uri>` resolves one URI. Authenticate the provider CLI first. Lade does not pick the login command. See that product's docs, then retry. `lade eval --ttl 5m <uri>` keeps the value in the hub for this cwd, like a rule's `ttl:` (up to 24h, `off`, capped by `max_cache`). Without `--ttl`, eval never uses the hub.

`.file` on the rule writes a temp JSON/YAML for the command, then deletes it. That is output, not the file provider.

```yaml
"deploy .*":
  .:
    file: secrets.yml
  API_TOKEN: op://DOMAIN/VAULT/ITEM/FIELD
```

### Tunnel

A local forward for this process. An env-var key gets an ephemeral local port unless `local=` sets one. A numeric key is a fixed port.

Lade binds the local port itself and relays to the provider, so holding the port is the claim. When a command uses another Lade tunnel to a different target on that fixed port, the new command waits up to 10 min for it to end, then gives up with a box. A tunnel kept only by its ttl gives the port up at once. A port another program holds, on any loopback or wildcard address, is refused with a box right away.

When a tunnel or a secret fails, the command is cancelled: it would run without what it needs, or reach the wrong listener. A human at a terminal first gets 5 s to press Enter and run it anyway, without Lade. In pre-exec, Lade empties `PATH` for that one command so the shell finds nothing to run and prints `Lade cancelled <command>.` (bash 3.2, macOS's `/bin/bash`, prints its own `command not found`). A command typed with its full path still runs.

The kernel frees the port when its holder dies: no lock file. Every tunnel runs in the hub, which restarts the provider if it exits. `kubefwd://` is the exception: kubefwd binds its own addresses, so Lade only checks the port is free before it starts. A restart that finds another program on the port fails the tunnel, and no command reuses it.

A tunnel stops with its command. `ttl:` on the rule's `.`, or a `lade ttl set` window, keeps it that long after the last command that used it. The next command to the same target reuses it, with or without a ttl of its own. Ctrl-C while tunnels connect stops them and cancels the command.

```yaml
"^psql":
  .:
    ttl: 8h
  DB_PORT: kubectl://k8s.example.com:6443/prod/default/service/postgres/5432
  1223: ssh://jump.example.com/db.internal/5432
```

An `ssh://` jump without a port takes it from `~/.ssh/config`. Lade runs its own ssh connection (`ControlPath=none`) and restarts it when the link dies. Mechanics: [docs/tunnels.md](docs/tunnels.md).

| Provider | URI | Query |
| --- | --- | --- |
| `kubectl` | `kubectl://<host>:<port>/<context>/<ns>/<kind>/<name>/<remote-port>` | `local=HOST:PORT`, `pod-running-timeout=` |
| `kubefwd` | `kubefwd://<host>:<port>/<context>/<ns>/<kind>/<name>/<service-port>` | `local=`, `domain=`, `selector=` |
| `tsh` | `tsh://<proxy>:<port>/app/<app-name>[/<target-port>]` or `.../kube_cluster/<cluster>/<ns>/<kind>/<name>/<remote-port>` | `local=` |
| `ssh` | `ssh://<jump>[:<port>]/<remote-host>/<remote-port>` | `local=` |

### Package

A CLI for the matched command, or a setup-only package. The key is the argv0 you type. If the binary is `tofu1.8`, the key is `tofu1.8`. Lade asks the tool manager to pin it, then puts that install first on PATH for this process.

```yaml
^tofu:
  tofu: mise://aqua/opentofu/opentofu@1.8.2
  TF_VAR_FOO: op://DOMAIN/VAULT/ITEM/FIELD
```

Today the URI scheme is `mise://`. That is how the current manager is addressed. A Homebrew binary on PATH is not the pin. `lade setup` walks toward `$HOME` once. A committed `mise.toml` or `mise.lock` in the repo is the plane: setup extends both. `$HOME` itself counts only for `~/lade.yaml`. Otherwise one `lade.lock` at the git root. A git repo in `$HOME` is not that root. Missing slots are resolved once and written.

| Command | Lock | Yaml |
| --- | --- | --- |
| `lade setup` | Install this version | Exact pins stay. A range may heal from `mise.toml` |
| `lade setup --unlock` | Ignore it this once, then rewrite | Resolve and install what yaml says now |
| `lade update` | Rewrite after a new resolve | Exact pins stay. Implied and ranged pins move to the latest match |
| `lade upgrade` | Untouched | Untouched. This is the Lade binary |

In a repo with `lade.lock`, a `mise` command sees the repo's pins at their locked versions above your own mise config: `mise ls`, `mise install` and `mise exec` work, and `mise use -g` still writes your global config. `mise use`, `mise unuse` and `mise lock` without `-g`, and `mise upgrade --bump`, are refused there: change a pin with `lade add package`, versions with `lade update`. In a repo with `mise.toml` or `mise.lock`, `mise` is left as it is. Lade keeps one mise config per lock, so `mise prune` keeps its installs, and picks versions within your mise `minimum_release_age`.

`lade teardown` is this repo only: pre-tool hooks and `?teardown=` on setup packages. It does not remove the shell wrap.

Optional `?setup=` / `?teardown=` run on `lade setup` / `lade teardown` in this repo.

```yaml
.:
  dcg: mise://github/Dicklesworthstone/destructive_command_guard@0.6.6?setup=install&teardown=uninstall
```

| Scheme | URI | What |
| --- | --- | --- |
| `mise` | `mise://<backend>/<package>@<version>` | A CLI pin. `lade add package` writes this. |
| `apm` | `apm://<registry-path>` | Setup-rule package only. Not a command pin. |
| `skills` | `skills://<registry-path>` | Setup-rule package only. Not a command pin. |

## Hierarchy

Walk cwd → `$HOME`. Later file overlays the same key. Child wins. Parent is the default. A command in `app/` uses `app/lade.yaml` over the repo root. `~/lade.yaml` is a parent like any other.

YAML `~` on a key cancels a parent value, whatever its family: `NAME: ~` and `.NAME: ~` cancel the same name, and never a value of their own body. `${NAME}` composes bindings of the same command. `.NAME` is intermediate: used to build another value, not exported.

Same directory must not have both `lade.yaml` and `lade.yml`.

A `lade.yaml` on the walk that does not load stops every command there: `lade --` and `lade mcp` refuse it, the shell hook cancels the line, and a pre-tool hook denies it to the harness. The message names the file and the error. Lade's own lines still run: `lade status` shows the error, and in a wrapped shell `eval "$(lade off)"` pauses Lade until the file is fixed.

## Observability

Opt-in. `log: true` on a rule records that the command ran, what matched, which package resolved. Values are never stored. The row is an audit snapshot at write time.

```yaml
.:
  .:
    log: true
```

```bash
lade log
lade usage
lade status
```

Queries stay on this git root. `--all` / `--global` reads wider, and is required outside a git root. Details: [docs/observability.md](docs/observability.md).

## Shell and harnesses

Same yaml. Same resolve. Humans type commands in a wrapped shell (pre-exec). Harnesses run commands through pre-tool hooks. `lade setup` writes both when needed. Limit harness installs with `lade setup --harness cursor` (repeat for several). If pre-exec is missing later, `lade status` and setup point at `lade hook enable --shell`. Harness hooks: `lade hook enable --harness <slug>` (recovery; hidden from default `--help`, see [docs/protocol.md](docs/protocol.md)).

A pre-tool hook reads the yaml of the directory the command runs in: the harness's working directory, then any leading `cd <dir> &&`. A bare `cd`, `pushd`, or `popd` is never wrapped, so the harness shell moves. A wrapped command runs in the harness's own shell, even when the harness started in a terminal with `lade on` in another shell.

### Require Lade on Claude Code

Commit the hook in `.claude/settings.json` to require Lade from everyone who clones the repo. With `"onFailure": "block"`, a missing or failing Lade blocks the command instead of running it without Lade:

```json
{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          {
            "type": "command",
            "command": "lade hook --harness claude",
            "onFailure": "block"
          }
        ]
      }
    ]
  }
}
```

Claude reads that file only in a session started at the repo root. Lade copies the hook, `onFailure` included, into the untracked `.claude/settings.local.json`, which Claude reads from any subdirectory. From a git worktree, Claude reads it at the main checkout's root, so the copy goes there. Lade writes the copy when a shell starts Claude Code, in the hourly check, and on `lade setup` or `lade hook enable --harness claude`. The command is the same, so Claude runs it once. Lade never moves or strips the committed hook, and `lade hook disable` leaves it. `lade status` shows it as `committed` (`blocking` or `not blocking`) and flags a local copy that is missing or differs from it.

### Require Lade on Cursor, OpenCode and Codex

Commit the repo hooks `lade setup` writes. They require Lade on Cursor and OpenCode: a missing or failing Lade blocks the command instead of running it without Lade.

- Cursor: the repo's `.cursor/hooks.json` carries `"failClosed": true`. A refresh adds it to a repo hook an earlier Lade wrote.
- OpenCode: the plugin in the repo's `.opencode/plugins/` blocks the tool call and says why.
- Codex: the hook rewrites lines and Codex decides what a failed hook does. Codex runs the command when the hook cannot run.

Home hooks (`--global`) leave a failure to the harness: Cursor and Codex run the command, and the OpenCode home plugin says why on stderr and runs it.

## When, users, approval

`when` is `always` (default), `human`, or `agent`.

```yaml
"^git ":
  - .:
      when: human
    SSH_AUTH_SOCK: sh://launchctl getenv SSH_AUTH_SOCK
  - .:
      when: agent
    SSH_AUTH_SOCK: 'sh://printf %s "$HOME/.ssh/agent.sock"'
```

```yaml
"deploy .*":
  API_TOKEN:
    alice: op://DOMAIN/VAULT/ALICE_TOKEN/FIELD
    .: op://DOMAIN/VAULT/DEFAULT_TOKEN/FIELD
```

```bash
lade user alice
```

A `disclaimer` withholds access. Review, then `lade approve <code>`.

## Commands

User-facing verbs. Internal injection mechanics (`set`, `unset`, bare `hook` on stdin) stay out of `lade --help`; see [docs/protocol.md](docs/protocol.md).

| Command | Role |
| --- | --- |
| `lade setup` | This repo: packages, lock, first-time pre-exec, pre-tool. `--unlock`, `--harness`. |
| `lade update` | Re-resolve implied and ranged pins; rewrite lock. |
| `lade teardown` | Remove repo pre-tool hooks; run `?teardown=`. `--global` wipes on-disk cache. |
| `lade add` / `lade remove` | Edit nearest `lade.yaml`. `add` runs setup. Flags: `--rule`, `--key`, `--uri`. |
| `lade on` / `lade off` | Toggle pre-exec snippets for this shell. |
| `lade user` | Set per-user secret map key. `--reset` for OS default. |
| `lade approve <code>` | After a `disclaimer`, or prefix `LADE_APPROVE=<code>`. Exit `3` when withheld. |
| `lade eval <uri>` | Resolve one secret URI to stdout. `--ttl 5m` keeps it in the hub. |
| `lade bench` | Time parse, match, hydrate. Hidden from `lade --help`. `--json`, `--timeout`. |
| `lade upgrade` | Install newer `lade` and `age-plugin-lade`. `--version`, `-y`. |
| `lade status` | Version, hooks, mise, providers, hub counts. `--json`, `--all`. |
| `lade ttl` | This binary's hub: cached key names and tunnels. `list`, `set 2h`, `unset`, `forget [KEY]`. Never values. |
| `lade log` / `lade usage` | Diary queries. See [docs/observability.md](docs/observability.md). |
| `lade mcp` | MCP bridge (below). |
| `lade -- <cmd>` | One-shot wrap (same as documented inject path). |

Progress tags: `(c)` cached from the hub, `(o)` overridden by a closer yaml, `(u)` unset. Manual: [docs/cli.md](docs/cli.md).

A vault edit does not evict RAM. `lade ttl` lists names. `lade ttl set 2h` raises the 5m default for this cwd on the hub, and keeps its tunnels that long. Ancestors and children share it. `lade ttl unset` clears this cwd. `lade ttl forget` (or `lade log prune --hub`) drops this binary's hub. Next hydrate refetches. [docs/cache.md](docs/cache.md).

`silent: true` on a rule skips secret progress lines for that rule. Provider URIs can **imply** a locked CLI on setup (`op://` → `op`, `vault://` → `vault`, …) even when the yaml has no `mise://` pin. `lade status` reports min CLI versions and `sdk` vs `cli` transport.

## MCP

When a harness needs MCP rather than shell rewrite:

```bash
# stdio server
lade mcp -- npx -y @modelcontextprotocol/server-everything

# remote Streamable HTTP
lade mcp https://example.com/mcp
```

Bindings become upstream headers (HTTP) or env for the child (stdio). Same rule matching, disclaimers, package pins, and diary as `lade -- <cmd>`. Details: [docs/architecture.md](docs/architecture.md).

## CI build

Build time only. Same yaml. Not production runtime.

```bash
curl -fsSL https://raw.githubusercontent.com/zifeo/lade/main/installer.sh | CI=1 bash
lade setup
```

Installer env: `OUT_DIR`, `VERSION`, `PLATFORM`, `ASSUME_YES`, `CI`, `DOWNLOADER` ([docs/env.md](docs/env.md)).

GitHub Action `zifeo/lade` (`setup-lade`): inputs `version` (default `latest`), `out-dir` (default `${{ github.workspace }}/.lade-bin`). Installs `lade` and `age-plugin-lade` with cache.

Image: `ghcr.io/zifeo/lade` (`linux` musl, `ENTRYPOINT` is `lade`).

## age plugin

`age-plugin-lade` lets [age](https://github.com/FiloSottile/age) hydrate a secret through Lade. The plugin execs `lade eval`. Keep `lade` next to it or on `PATH`. Post-quantum keys from age 1.3 (`age1pq1`, `AGE-SECRET-KEY-PQ-1`) also need `age-plugin-pq` on `PATH`. The age 1.3.2 release and mise ship it. Homebrew's `age` does not.

```bash
cargo install age-plugin-lade --locked
```

From this repo the plugin is `crates/age-plugin-lade`:

```bash
cargo install --path crates/age-plugin-lade --locked
```

## More

A command can build one value from another (`${NAME}`), run a shell snippet (`sh://`), or pull a field from age or SOPS. Blueprint: [docs/architecture.md](docs/architecture.md). T tickets and internal env: [docs/protocol.md](docs/protocol.md), [docs/env.md](docs/env.md). Provider examples: [examples/providers/lade.yml](examples/providers/lade.yml).

CLI manual (every public verb, examples, loader marks): [docs/cli.md](docs/cli.md). `lade log` and `lade usage` flags: [docs/observability.md](docs/observability.md).

CI that talks to 1Password without a person: set `1password_service_account` on `.` (per-user map supported; see examples).

## Development

Users: mise pins `lade`. The binary on PATH is the CLI and the hub. Each image has its own socket, so several hubs can be up. A hub exits after 1h idle with nothing cached, and within a minute once a reinstall replaces its binary. Cache does not cross binaries.

Local work: `cargo install --path .` must beat every mise lade on this machine. One global mise setting, once:

```bash
mise settings add disable_tools github:zifeo/lade
```

`which` may still show the mise shim. That shim execs `~/.cargo/bin/lade`. Do not set `MISE_DISABLE_TOOLS` in the shell. mise reads this file at activate.

```bash
eval "$(lade off)"
eval "$(cargo run -- on)"
cargo test --workspace --locked
eval "$(cargo run -- off)"
eval "$(lade on)"
```
