# Changelog

All notable changes to [Lade](https://github.com/zifeo/lade) are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Release notes are also published on [GitHub Releases](https://github.com/zifeo/lade/releases).

## [Unreleased]

### Added

- **Remote resolution**: `lade connect <path> -- ssh …` (or `tsh ssh …`) fetches the `lade.yaml` walk of that path on a remote machine, shows it, and resolves it on this laptop with the laptop's own providers, as a local Lade would: an unlock, a Touch ID or a `tsh login` happen on the laptop. On the remote, every secret provider ref then resolves through the laptop, and every tunnel but `kubefwd` keeps its port there and runs on the laptop. Run it once per path: every `lade connect` over the same transport shares the one link the laptop hub keeps up and restarts after a drop. The laptop answers only with what the walks it resolved yield, a ref the remote rendered from a template of the walk included, a `file://` of the remote or another body filling it, and resolves a value again once its ttl is over. Disclaimers and `when` apply on the remote, as locally. Each value is encrypted to a key the requesting command generated. While attached, a command exits 4 when the link is down or the laptop's provider fails, 5 for a ref or tunnel the laptop's resolution does not yield, and 6 for a walk no `lade connect` resolved, an edited `lade.yaml` included, each with the `lade connect` line to run. `file://`, `sops://`, shell sources, packages and `kubefwd` stay on the remote. The laptop records every link event as a `remote` diary row. `lade detach` ends it on either side. See `docs/remote.md`.

- **vals provider**: a `ref+<backend>://<path>` value resolves as a [vals](https://github.com/helmfile/vals) reference (`awsssm`, `tfstate`, `k8s`, KMS, …) through the vals CLI, one call per hydrate, so a reference copied from the vals documentation or a helmfile works as it is. On an attached remote, it resolves on the remote. A map, a list, a number or a boolean becomes its JSON text, and null fails. Setup pins the vals CLI.

- **Beta pre-releases**: a version such as `0.20.3-beta.1` ships as a GitHub pre-release with every binary, and never becomes the latest release or the image's `latest` tag. Install one by naming it: `VERSION=0.20.3-beta.1` for the installer, `version: 0.20.3-beta.1` for the Action, or `lade upgrade --version 0.20.3-beta.1`.

- **`lade usage --ttl 30m` and `lade usage --missed`**: the first lists, per rule, the fetches a cache `ttl:` of that duration would have served and the time they took. The second lists the `^` rules of this directory whose tool ran later in a line no rule matched, as in `timeout 60 tofu plan`. Both only report.

### Changed

- **Private bindings are cached**: a `.NAME` secret stays in the hub for its body's `ttl:` like any other secret, instead of being fetched on every command. The command still never receives it.
- **`lade log` and `lade usage` on a large diary**: they check the rows they return, and that no row of the diary is missing, instead of walking every repo's rows first. An edit to a row outside the answer is for `lade log verify`.
- **`lade log prune --keep` shrinks the file**: the space of the deleted rows goes back to the disk, instead of staying in `events.db`.
- **`lade status`**: the log line gives the rows of this repo and of every repo, beside the size of the whole file (`total_events` in `--json`). A latest release the last check could not confirm reads `last known`, and one older than a beta you run reads `older than this build`.
- **Release check**: a check GitHub refused is tried again after an hour instead of a day.
- **A rewrite says what it is**: the pre-tool rewrite that starts a wrap now answers Claude Code and Codex with a `permissionDecisionReason` and an `additionalContext` naming the Lade wrap, so the harness's reviewer and model see that `lade` wraps the command they asked for instead of an unknown binary. Cursor and OpenCode answers are unchanged.
- **`mise` in a Lade repo**: in a repo with `lade.lock`, a `mise` command reads the repo's pins at their locked versions above your own global and project mise configs, `mise.local.toml` and `conf.d` included, instead of a config that hid every other one. `mise use -g` writes your global config again. `mise use`, `mise unuse` (`rm`, `remove`) and `mise lock` without `-g`, and `mise upgrade --bump`, are refused there and name `lade add package` and `lade update`. In a repo with `mise.toml` or `mise.lock`, or one with no `lade.lock` yet, `mise` runs as it is.
- **Release age**: `lade setup` and `lade update` resolve a version only among the releases your mise `minimum_release_age` admits in the repo, `minimum_release_age_excludes` included, and a value you export applies as it is. A mise that cannot report its settings there, or reports them in another shape, fails the resolve.
- **A command a signal ends**: Lade exits 128 plus the signal's number, as a shell reports it (143 for SIGTERM, 130 for SIGINT), instead of 1. This holds on `lade --` and for a `lade mcp` stdio server alike.
- **`file://` without `?query=`**: the value fails with the File provider's error instead of becoming its own text. Write `!file://...` to keep the text raw.
- **A broken `config.json`**: every path that resolves the Lade user fails on a `config.json` it cannot read or parse, instead of falling back to the OS user there. The pre-tool hook hands a matched line that binds something to the wrap, which fails it, so a harness that does not block on a hook error never runs the line bare.
- **An empty `$USER`**: it names no Lade user, so `$USERNAME` applies, instead of the empty name.
- **`alice: ~` in a per-user map**: it cancels the parent's value for that user, as `~` on the key does, instead of leaving it in place.
- **SDK `tsh kube login`** (breaking for SDK users): `lade_sdk::network::ensure_provider_preflight` no longer runs `tsh kube login`. Call `tsh_kube_login`, which stops the login when its callback says so.
- **Diary queries outside a git root** (breaking): `lade log`, `lade usage`, `lade log share` and `lade log prune --keep` run outside a git root exit 1 and name `--all`, instead of reading, packing or pruning every repo.
- **A missing pin beside the command's own**: when a matched rule pins a CLI that is not installed, other than a login shell pinned for another command, the command fails and names `lade setup`, instead of running with whatever `PATH` holds for it.
- **An untracked `mise.toml` or `mise.lock`**: in a git repo, a mise file git lists as untracked is not the lock plane, and setup uses `lade.lock` at the git root, as the README's "committed" says. The other mise file beside a tracked one still belongs to its plane.
- **The installer without a SHA256 tool**: when the release publishes a checksum and neither `sha256sum` nor `shasum` is installed, the installer fails and says which tool to install, instead of installing unverified.
- **Which `lade ttl set` window applies**: the nearest one, counted in path components, as `docs/cache.md` says, instead of the one on the longest path. At equal distance a parent's beats a child's, and two children's settle by path, so the answer no longer depends on the hub's order. Setting a window restarts only the rows it is the nearest window of, so a nearer window keeps its ttl.
- **A harness at a terminal**: `lade add` and `lade remove` ask it nothing and name the missing flag, as `lade setup` does, and `lade setup` and `lade update` show it no colour, spinner or progress lines.
- **A binding named `PATH` beside a pin**: when a secret binding and a mise pin set `PATH` to different values, the command fails and names `PATH`, as for any other variable, instead of the pin's `PATH` replacing the binding's.
- **`--pretool` inside the command**: Lade reads `--pretool` only among its own options, so `lade -- tool --pretool=abcd` passes the argument to `tool` instead of taking `abcd` as a ticket id.
- **A pin key that names no binary** (breaking): Lade puts on `PATH` only the install's file named like the key. A key named after something else, such as `json: mise://aqua/jqlang/jq@1.7.1`, fails like a missing pin, instead of putting the package's own binary first.
- **A malformed `mise://` value** (breaking): every `mise://` value is a pin, so an unknown backend, or the mise CLI form inside the URI (`mise://github:owner/repo@1.0.0`), fails and names the URI to write, instead of being exported as a raw value.
- **The lock plane in a repo**: the plane walk stops at the git root, so a `mise.toml` or `mise.lock` above the repo is no longer its plane, and `.config/mise/config.toml` counts as a plane file.
- **`lade update` on a narrowed range**: a locked version the yaml's range no longer holds is replaced by the highest listed match, instead of being kept because it is newer.
- **A mise outside the supported range**: no mise run falls back to it, a wrap's environment lookup and `lade add`'s version queries included. The command fails and says how to get mise.
- **`LADE_BIN`**: a set `LADE_BIN` names the `lade` that `age-plugin-lade` and the OpenCode plugin run, ahead of the one next to the age plugin, the one the OpenCode plugin was written for, and the one on `PATH`, as in 0.20.2. One that is not a file fails: the age plugin's error says to point it at `lade` or unset it, and the OpenCode plugin names it on stderr, where 0.20.2 passed the line on without a word.
- **An unknown key in a rule's `.` block** (breaking): the load fails and names the key and the keys the block takes, instead of ignoring it, so a misspelled `disclaimer:` no longer drops the human approval without a word. The old `silence:` fails too: write `silent:`.
- **`lade eval` of a tunnel or package URI**: it fails without `--ttl` too, instead of printing the URI as its value and recording an access.
- **`LADE_VAULT_HTTP`**: plain HTTP to Vault, a seam for tests, reaches only `localhost`, `127.0.0.1` and `[::1]`, as `lade mcp` allows, and any other host fails, since the token travels in clear.
- **A tunnel on port 0** (breaking): a tunnel key `0`, or a `local=` port 0, fails the binding, instead of listening on a port the kernel picks while the tunnel records 0.
- **mise backends** (breaking): a pin's backend is one `mise backends ls` prints, so `ubi`, `pypi`, `spinel` and `packslip` pins parse, and `pkgx`, which mise refuses, fails with the unknown backend error.
- **`lade setup` from a shell with no profile hook**: started from tcsh, ksh, `sh` or an IDE task, setup names that shell, skips the shell hook and wires the repo, instead of failing before it wrote anything.
- **A malformed login shell pin in the pre-tool hook**: a `zsh: mise://foo/zsh@1` on a matched rule sends the line to the wrap, which fails it as `lade --` does, instead of letting the harness run it bare.
- **`lade log share` and the sender's paths** (breaking for scripts that look for the old name): a pack names your files relative to the repo or home they ran in, in every field: `argv`, `agent`, each binding's URI (`file:///Users/me/s.json` becomes `file://~/s.json`), each match's `file` and `rule`, and `command`. A path under the repo is relative to it, one under the home is `~/...`, any other keeps its last component. The default name is `lade-$FROM-$TO.tar.gz`, without your user name.
- **The installer and `PATH`**: when `OUT_DIR` is not on `PATH`, the installer adds it to your login shell's profile, the file `lade setup` writes its hook to, on one line marked `# lade-path-do-not-edit`, instead of printing the `export` line. A second run, and a profile that already adds the directory, change nothing, and `lade setup` keeps that line. The GitHub Action leaves the runner's profile as it is.
- **The hub's security model**: `docs/cache.md` states it: the hub serves the processes of its user and protects their values against other users.
- **A `lade.yaml` that does not load** (breaking): pre-exec cancels the line and the pre-tool hook answers with the harness's deny (Claude Code and Codex `permissionDecision: "deny"`, Cursor `permission: "deny"`, OpenCode a rewrite to the wrap, which fails), as `lade --` and `lade mcp` already refused it, instead of exiting 1 so the shell or a harness that does not block on a hook error ran the line bare. The message names the file, the error and the way out. Lines that start Lade still run, and the shell hook runs `eval "$(lade off)"` unwrapped, so it pauses Lade while the file is broken. A key that is not a valid regular expression names its file.
- **The binary a pre-tool rewrite starts**: the rewrite always names bare `lade`, which the harness's shell resolves on its `PATH`, also when the hook ran by an absolute path and no `lade` is on `PATH`, where it named that path. A path invocation no longer rewrites to `current_exe`, as the 0.18.0 entry on the hook bin name said; a hook line `lade hook enable` writes still may.
- **`lade add`, `lade remove` and comments**: both edit `lade.yaml` line by line, changing only the binding's lines and the rule's key line when they add or drop the whole rule, and keep every comment, blank line and the formatting of every other line, instead of writing the whole file anew through the YAML serializer. Setup's write-back of a `@latest` pin does the same. A rule written in flow style (`^jq: {jq: ...}`), or any edit that would not read back as the file with that one binding changed, fails the verb and leaves the file unchanged.
- **Requiring Lade on Cursor and OpenCode** (breaking for a clone without Lade): the repo's Cursor hook carries `"failClosed": true`, so a missing or failing Lade blocks the command instead of Cursor running it without Lade, and a refresh adds it to a repo hook an earlier Lade wrote. The OpenCode plugin in a repo's `.opencode/plugins/` blocks the tool call, saying why, when it cannot start Lade, Lade exits non-zero, or its answer is not JSON. Home hooks leave a failure to the harness, and the home OpenCode plugin says why on stderr, an answer it cannot read included. On Codex the harness decides, since its hooks have no failure policy. See the README, Require Lade on Cursor, OpenCode and Codex.

### Fixed

- **A busy hub is no longer called down**: `lade status`, `lade ttl`, `lade ttl forget` and `lade log prune --hub` wait up to 2 s for the hub, instead of 20 ms. On a loaded machine, `lade ttl forget` printed `hub: down` and left the cached secrets in the hub.
- **A prompt in a masked command**: at a terminal, a command run through `lade --` with secrets reads a line again: Enter ends it and what is typed shows, so `tofu apply` and `terragrunt force-unlock` take their `yes`. Lade kept the terminal in raw mode, where Enter never ended the line.
- **A prompt under a long secret**: masking holds back only output that may be the start of a secret, instead of as many bytes as the longest one, which hid the end of `Enter a value: ` until it was answered.
- **A pipe at a bash prompt**: a line such as `printenv X | tr a-z A-Z` gives the prompt back once it ends. The hub it started, or a daemon its provider left behind, kept the line's pipe open, and `tr` waited for its end. A provider the pre-exec hook runs no longer gets the other files the shell had open, such as an `exec 3<key`.
- **`lade on` twice in one bash**: a second load, from a profile that holds the line twice or from the reload `lade upgrade` prints, keeps the hook and runs the rest of the profile. It removed the hook, installed none, and ended the `.bashrc` there. The hook now embeds bash-preexec 0.7.0.
- **`PROMPT_COMMAND` set after `lade on`**: in bash, the secrets of the next lines no longer stay in the shell.
- **A tunnel's port on macOS** ([#253](https://github.com/zifeo/lade/pull/253)): a provider forked while a tunnel opened its listener kept that listener across its exec and held the port after the tunnel was released. A provider now closes every inherited descriptor above stdio at exec.
- **`mise prune` and Lade's installs**: Lade keeps one mise config per lock that names each tool of the lock at its locked version, written by `lade setup` and `lade update` and loaded again by the hub when it checks for a release, so `mise prune` and mise's prune after `mise upgrade` keep them. A config whose lock is gone is deleted.
- **A ranged pin and `mise`**: a `mise` command in a Lade repo got the yaml range, which mise 2026.12 refuses ("forbidden character '>'"). It now gets the locked version, and fails and names `lade setup` when the lock holds none.
- **`mise install` writing `lade.lock`**: the lock beside Lade's mise config was a link to the repo's lock, which `mise install` updates. It is now a copy.
- **A masked command and a job its shell leaves behind**: the command ends with its shell, instead of waiting until that job closes the terminal. Ctrl-C under bash 3.2 left such a job: it interrupted the shell after the command's last step had started.
- **A shell profile Lade cannot read**: `lade hook enable --shell` and `lade hook disable --shell` fail and name the file, instead of replacing it with Lade's line alone. `lade setup` names the file, writes no shell hook and wires the repo, since it cannot tell whether that profile has the hook, instead of writing a second one or failing. Editing the profile keeps its last newline.
- **The installer and a release without `age-plugin-lade`**: it says it installs `lade` alone, as `lade upgrade` does, instead of skipping the plugin without a word.
- **The walk from outside `$HOME`**: a command run in `/tmp` or `/srv` no longer reads a `lade.yaml` in a directory that contains `$HOME`, such as `/`. A `$HOME` with a trailing slash or behind a symlink stops the walk too.
- **A lookaround key past its bound**: a command regex whose evaluation hits the backtrack bound fails the command and names the key, instead of reading as no match and running without the rule's access. The pre-tool hook hands the line to the wrap, which fails it, instead of failing the hook.
- **A `.NAME` that holds a tunnel or a package**: the command fails and names the key, instead of dropping it without a word.
- **A `.NAME` beside a public tunnel, pin or package of its name**: the command fails as for two secrets, instead of exporting the public one while the reference reads the private one.
- **A broken `${NAME}` reference**: a reference to no secret binding, or a cycle, fails the command when Lade plans it, before a 1Password service-account token is fetched or a tunnel starts.
- **The `(o)` mark**: a secret that replaces a parent tunnel, pin or package is marked overridden, as one that replaces a secret is.
- **A reference to a cached binding**: a binding served from the hub feeds `${NAME}` in another binding like a fetched one, instead of failing with a missing dependency.
- **Private bindings in output and the diary**: the value of a masked `.NAME` is masked in the command's output and scrubbed from the stored command line, even when the command gets it only inside another binding.
- **1Password at a terminal**: `op inject` gets the terminal while it runs, so it can ask for the account password instead of stopping until its timeout.
- **A missing CLI in a `lade add` lookup**: the error names the provider and where to install it, as a hydrate does.
- **A diary row that prepared nothing**: a matched rule that only pins a login shell for another command, or a setup package on `.`, leaves a `seen` row on `lade --`, pre-exec and `lade mcp`, as on the pre-tool hook, instead of `access`. A private `.NAME` secret alone now makes the row `access`.
- **`log` on a pre-tool `cd`**: a `cd`, `pushd` or `popd` line, and an MCP verb whose plan fails, follow the `log` of the rules that matched them, not every loaded rule's.
- **A stale lock in the diary**: a row names a package's locked `version` only when that version agrees with the yaml pin, as `docs/observability.md` says.
- **The count after a broken row**: `lade log` and `lade log verify` say how many rows verify after the break, instead of the rows that follow it by sequence number.
- **`git_commit` on a branch**: a row in a linked worktree, or in a repo whose refs `git gc` packed, records the branch's commit instead of none.
- **`lade log prune --keep` in a repo**: rows recorded outside any git root stay, instead of being deleted with the repo's old rows.
- **`lade upgrade` and `age-plugin-lade`**: the plugin is written beside `lade`, from the release Lade now runs, instead of over the running `lade`, and a missing plugin is installed when Lade is already current.
- **A failed checksum download in the installer**: only a 404 on the `.sha256` installs unverified with a warning. Any other failure, a 5xx, a timeout or a TLS error, stops the install.
- **A setup package on a command rule in the pre-tool hook**: the hook hands the line to the wrap, which refuses it, instead of letting the harness run it bare.
- **An implied CLI pinned on another rule**: a wrap uses the yaml pin of that CLI from any rule of the walk, as setup locks it, instead of the implied range.
- **`@latest` in a parent `lade.yaml`**: a wrap writes the resolved version into the yaml that holds the pin, instead of looking only at the nearest one.
- **mise version queries**: `mise latest`, `mise ls-remote` and `mise search` run with the user's mise configs ignored, as installs do, and `.tool-versions` files are ignored too.
- **The README examples**: the OpenTofu pin's key is `tofu`, its binary, and the `dcg` pin is written `mise://github/...`.
- **`lade log share` and a home prefix**: a path is cut at the home or git root only at a directory boundary, so `/Users/samantha` is no longer cut to `antha` under home `/Users/sam`.
- **An env conflict error**: when a secret, a tunnel or a mise pin set one variable to different values, the error names the variable and its two sources, and no longer prints either value.
- **`lade add` and `lade remove` on failure**: `lade add` checks the edited file loads, a `--rule` that is no regular expression included, before it writes it, and `lade remove` of a binding the file does not hold fails without rewriting the file.
- **A pre-tool hook without `--harness`**: the payload's event names the harness before any environment variable, so a harness started from another harness's terminal gets its own reply format instead of one it ignores.
- **The OpenCode plugin**: it shows Lade's stderr, and says when it cannot start `lade`, instead of dropping both. A refresh rewrites a plugin an earlier Lade wrote instead of reporting it as edited by hand.
- **An unreadable hook file in `lade status --json`**: a hook or committed Claude file Lade cannot read carries an `error` naming the file and why, instead of reading as absent.
- **`lade mcp` to `http://[::1]`**: plain HTTP to the IPv6 loopback is allowed like `localhost` and `127.0.0.1`.
- **`lade eval --ttl` under a window**: `lade ttl set` no longer restarts or changes the ttl of a value `lade eval --ttl` cached.
- **A partial hub hit**: a command whose rule body the hub served in part no longer stores the body again, which restarted the clock of the values it did not fetch.
- **`lade ttl forget KEY`**: the dropped value is zeroed before it is freed, as a whole row is.
- **A pre-tool payload that is not UTF-8**: the hook allows the tool call with its "not JSON" warning, instead of failing, which a committed `"onFailure": "block"` turned into a blocked call.
- **`lade hook enable --global --harness claude` in a repo that commits the hook**: it is refused like a repo hook, even before the local copy is written, instead of adding a home hook that runs beside the committed one.
- **A harness config Lade cannot read**: a hook file that is not UTF-8, or not readable, fails the write and stays as it is, instead of being replaced by Lade's hook alone.
- **A home hook from a cargo build**: a `lade` under any cargo target directory, a custom profile or `CARGO_TARGET_DIR` included, is written as `lade`, instead of pinning that build.
- **A repo hook file that is not valid JSON**: the hourly notice and a harness launch report it, as they do a home file, instead of only `lade status --json`.
- **An unreadable hook file in `lade status`**: the table says `unreadable`, instead of `missing` or `none`.
- **`lade mcp` over HTTP**: each server message reaches the client with its own bytes, only joined on one line, so a large or non-canonical number is no longer rewritten.
- **1Password service accounts in a wrap, pre-exec and pre-tool**: a secret whose rule names no `1password_service_account` gets no token, instead of the last account another matched rule named.
- **`.file` outputs of a cancelled command**: an env conflict with a mise pin, or a Ctrl-C while tunnels start, leaves no `.file` output behind. The file is written once the secrets and tunnels are all ready.
- **A command run anyway with a pin**: it gets the `PATH` Lade had before the pin, as it gets no other access.
- **Ctrl-C while fish's pre-exec hook installs a pin**: the line is cancelled with exit 130, instead of fish running it once the hook died.
- **A `lade add` lookup that asks**: the provider's list CLI gets the terminal while it runs, so `op item list` can ask for the account password instead of stopping until its timeout.
- **A pending pre-exec ticket from another directory**: `lade set` takes its secrets without reading or filling the hub cache, as a wrap does.
- **The line after a withheld disclaimer**: `lade set` replaces the pending ticket without a call to the hub, so a line whose rules only cancel keys connects to no hub. The hub's copy expires on its own.
- **A corrupted pre-exec snapshot**: `lade unset` also unsets the tunnel variables the ticket names.
- **A quoted value in front of a command**: the diary drops `TOKEN='a b' cmd`'s assignment whole, instead of storing `b' cmd`.
- **`age-plugin-lade` without a labels request**: a post-quantum and a classic key are refused in one file even when the client wraps without asking the labels first.

- **A withheld disclaimer in pre-exec**: the line is cancelled like any refusal instead of running without its secrets, and `lade approve <code>` then runs it once, in bash, zsh and fish. Before, the hook's `lade unset` deleted the pending ticket, so approve found nothing.
- **A ticket for another line**: a wrap or `lade set` uses a ticket only when it holds the same command, so a pending ticket left in `LADE_T` never gives the next line its disclaimer or secrets.
- **`lade approve` after `cd <dir> &&`**: approve resolves the withheld line's leading `cd` from the directory it runs in, so `cd infra && tofu apply` withheld in the repo root is approved from there.
- **A pre-tool rule Lade cannot plan**: a matched command whose binding is not a valid env name, or that is declared both public and private, is rewritten to the wrap, which names the error and exits 1, instead of running bare.
- **`lade mcp` pins**: a stdio server gets its matched rules' package pins, the locked CLI of an `op://` binding included, and plans and acquires its access as `lade --` does.
- **A hub that cannot guard its memory**: a hub that cannot turn off its core file, or on Linux make itself not dumpable, caches no secret, and `lade status` says `cache off` and why, instead of caching as if guarded.
- **A Lade that cannot read its own executable**: it reaches no hub, so lookups miss and tunnels fail saying why, instead of sharing one fallback socket with every other such binary and replacing its hub on every call.
- **The hub socket's mode**: the socket is created owner-only, and a hub that cannot make it `0600` does not serve, instead of serving with the umask's mode.
- **A busy orphan hub**: a hub whose binary or socket was replaced exits within a minute even while old clients keep calling it.
- **`CARGO_BIN_EXE_lade` in a release build**: a release Lade starts its hub from its own executable, whatever the environment holds.
- **A kubefwd tunnel that lost its port**: when a restart finds another process on the port, the tunnel fails and no command reuses it, instead of staying ready and sending the next command to that process. This also holds when the other process listens beside kubefwd on another address, and when kubefwd exits at once because the port is taken, instead of retrying while the tunnel still reads as ready. A first start beside another listener fails the same way.
- **A failed tunnel start and a retry**: every command that asked for a start that failed gets its error while it holds its lease, even when another command retried the same target in between.
- **`lade upgrade` checksums**: the release archive of `lade` and of `age-plugin-lade` is checked against the `.sha256` published beside it, and a mismatch replaces nothing. A release with no checksum installs with a warning that names the missing file, as the installer does.
- **The installer on another 64-bit machine**: `riscv64`, `ppc64` and other machines the release does not build for stop with the list of targets, instead of downloading the x86_64 binary.
- **The installer's prompt**: `ASSUME_YES=true` skips it like `ASSUME_YES=1`, and `CI=false` or `CI=0` is not CI, as Lade itself reads it. The missing-checksum warning names the `.sha256` file.
- **The GitHub Action and `latest`**: the Action resolves `latest` to a version before its cache key, so a cached binary no longer stands in for every later release, and it installs again when `age-plugin-lade` is missing.
- **`lade setup` outside a git repo**: it installs no package and writes no lock beside a `mise.toml` it finds there, except in `$HOME`'s own mise files when it runs in `$HOME`, and its report says which.
- **`lade teardown` and a pin it cannot parse**: teardown fails with the parse error instead of skipping that pin's `?teardown=`.
- **`lade upgrade` and the managed mise**: after an update, the managed mise is refreshed without reading the `lade.yaml` walk of the current directory.
- **An unsealed diary row**: Lade seals rows that have no seal only when it adds the chain to a diary written before 0.19.0. In a chained diary such a row is a break `lade log verify` reports, instead of being sealed on the next open.
- **`lade log share` and `lade log prune` on a broken chain**: both warn as `lade log` does before they reseal what they read.
- **A pre-tool hook that cannot write its ticket**: the hook writes no row of its own, so the wrap's row is the only one for that command.
- **`--source local`**: every source is opened read-only, the live diary included.
- **Two rows for one MCP call**: when a call's second hook appended a copy because another row came between, `lade log` and `lade usage` count that `tool_use_id` once, its newest row.
- **A ttl on a failed command's tunnels**: when one tunnel of a command fails, its other tunnels still starting stop with it, as 0.20.0 says, even with a rule `ttl:` or a `lade ttl set` window. A ttl keeps only a tunnel that came up.
- **`~` beside a value of its name**: in one rule body, `TOKEN: ~` cancels only the parent's `TOKEN`, never the body's own `.TOKEN`, instead of depending on the order Lade read the body in. `.NAME: ~` cancels a public tunnel, pin or package `NAME` too, as it cancels a secret.
- **A cache lookup while another command starts the hub**: it waits for the start lock only within its deadline and then misses, instead of waiting as long as the other command holds the lock.
- **A pre-tool wrap that only cancels keys**: it asks the hub for no notice slot, so it starts no hub, like a plain command.
- **`lade status` and a `config.json` it cannot read or parse**: the max cache row shows the error and the cache as off, and `ok` is false, instead of status failing before it prints.
- **A `lade ttl set` window in `/`**: it covers every directory, and a command run in `/` shares a child's window, as for any other directory.
- **The diary `version` of `op`, `cargo` and other CLIs whose lock key is their tool id**: a row names the locked version when the lock keys it as `aqua:1password/cli` or `rust`, as a wrap reads the lock.
- **`@latest` with a lock entry**: `lade setup` and `lade update` write the version they take into the yaml that holds the pin, instead of leaving `@latest` until a wrap runs it.
- **`--pretool <id>` with no home**: Lade stops with the box that asks for `HOME` or `LADE_CACHE_DIR`, instead of a panic.
- **A `.file` output `lade unset` cannot remove**: the shell still gets its previous environment back, then `lade unset` fails and names the file, instead of failing before the restore and leaving the command's values in the shell. The other outputs are still removed.
- **A hook config Lade cannot read, on removal**: `lade hook disable`, `lade teardown`, and the check for a Lade hook in the other place on `lade hook enable` and `lade setup`, fail and name the file, instead of reading it as a file without a Lade hook.
- **A hook file that is not UTF-8 in the notice box**: the hourly notice and a harness launch list it, as `lade status` does, instead of skipping it.
- **An error that ends a harness's invocation**: it is one `lade: error:` line, instead of an `Error:` line and its `Caused by:` lines.
- **A finished wrap written `lade inject --pretool=<id> ...`**: the pre-tool hook reads `--pretool` after `inject` as the wrap does, and leaves the line as it is instead of wrapping it again.
- **A `lade mcp` client that leaves while a stdio server restarts**: Lade exits with the server's code instead of 0, and with 1 when the server could not start at all.
- **A later `.` body over a command rule's setup package**: it replaces the package as any later body does, so the command runs with the `.` binding instead of being refused.
- **`lade unset` and `.file` outputs**: it deletes the files its line's ticket records, which Lade wrote for that command, instead of every `.file` path the line's rules name when it finds no ticket. A command run anyway after a `.file` path that already existed failed it no longer loses that file to the `lade unset` after it.
- **`lade unset` and a `lade.yaml` broken while the command ran**: it reads no yaml, so the shell still gets its previous environment back, instead of exiting 1 before the restore.
- **`lade unset` in a shell started inside a pre-exec command**: when that shell's `lade set` failed before it could unset `LADE_T`, the inner `lade unset` leaves the outer command's ticket, `.file` outputs and tunnels, instead of taking them as its own.
- **`lade mcp` and a stop signal**: `SIGTERM`, `SIGINT` or `SIGQUIT` deletes its `.file` outputs before it exits, for a remote URL too, and a remote bridge ignores a hangup as a stdio server's does, instead of dying with the files left behind.
- **`eval "$(lade off)"`**: the hook it removes no longer leaves that line's values in the shell; the `off` code restores them first, in bash, zsh and fish.
- **A pre-tool line no rule matches, with `log` on and a `config.json` Lade cannot read**: it runs as sent with a warning, as a bare `cd` does, instead of failing the hook, which a blocking harness turned into a blocked command.
- **An OpenCode plugin of the other API in an interactive `lade setup`**: setup offers it with the other pending harnesses and writes the plugin of the installed `opencode`, as `lade hook enable` and a non-interactive setup do, instead of skipping it.
- **The providers `lade status` lists beside a `config.json` it cannot parse**: they are those of no Lade user, as every other path resolves none, instead of the OS user's.
- **`lade set` in a shell Lade cannot name**: it fails before it reads `lade.yaml`, like the other failures that come before a cancel.
- **A shell started inside a pre-exec command**: its first `lade set` writes a ticket of its own and leaves the outer command's, so its `lade unset` no longer deletes that ticket or releases the tunnels the outer command still uses.
- **A command `lade approve` runs**: it gets the `LADE_APPROVE` Lade started with, instead of the code `lade approve` set for itself.
- **A command line Lade cannot parse, from a harness**: the error is one `lade: error:` line, instead of clap's usage text. A cache root Lade cannot use reads the same way.
- **A bare `cd` the pre-tool hook cannot plan**: with a `config.json` Lade cannot read, a line that is only `cd`, `pushd` or `popd` runs as sent with a warning, instead of being rewritten into a wrap that fails.
- **An MCP verb the pre-tool hook cannot plan**: the call is allowed with a warning, as MCP verbs always are, instead of failing the hook, which a committed `"onFailure": "block"` turned into a blocked call.
- **`lade mcp` over HTTP and a response cut in transport**: a body or an event stream that breaks off answers the request with a JSON-RPC error and the bridge goes on, as for a request that cannot be sent, instead of ending the bridge.
- **A pre-exec `lade set` that only cancels keys**: it sends the hub no ticket and asks for no notice slot, so it starts no hub, as the pre-tool wrap does.
- **`lade setup` in CI under no known shell**: setup reads `CI` before it looks for the shell that started it, so it wires the repo instead of failing.
- **`lade upgrade` and a failing mise refresh**: the reload hint prints before the managed mise refresh, so a refresh that fails still tells the user to reload each terminal.
- **mise config file variables**: every mise run Lade starts drops `MISE_SYSTEM_CONFIG_FILE`, `MISE_OVERRIDE_CONFIG_FILENAMES`, `MISE_DEFAULT_CONFIG_FILENAME` and their `.tool-versions` twins, so a user's mise config cannot change a pin through them.
- **A nested shell whose `lade set` failed**: `lade unset` restores only the snapshot its own line took, so a shell started inside a pre-exec command keeps the outer command's secrets, pinned `PATH` and mise config when its own line's `lade set` fails before it prints, instead of taking the outer command's previous environment.
- **A `log`-only pre-tool match and a broken `config.json`**: a line whose matched rules bind nothing and ask no disclaimer runs unchanged with a warning, and its row is lost, as an unmatched line does, instead of going to the wrap that fails it.
- **An empty `PreToolUse` entry of the user**: removing Lade's Claude Code or Codex hook keeps an entry the user left with no hook, and drops only the entries that removing Lade's hooks emptied.
- **Docker image release**: a release asset GitHub answers with a 404 just after its upload is fetched again for a minute, instead of failing the image build.

## [0.20.2] - 2026-11-09

### Changed

- **The committed Claude hook applies by itself** ([#243](https://github.com/zifeo/lade/pull/243)): when the committed `.claude/settings.json` holds a Lade hook, the hook refresh (a shell that starts Claude Code, and the hourly check) writes its copy in `.claude/settings.local.json`, so a session started in a subdirectory runs Lade with no `lade hook enable`. With a Lade hook in the home config, nothing is written and `lade status` still flags both.

### Fixed

- **Claude Code in a git worktree** ([#243](https://github.com/zifeo/lade/pull/243)): Claude reads `.claude/settings.local.json` at the main checkout's root, not at the worktree's, so the copy Lade wrote at the worktree root never ran in a session started in a subdirectory. The repo plane now writes the Claude hook in the main checkout, removes a Lade hook left in the worktree's own `settings.local.json`, and the `lade status` notice names the right path.
- **Docker image release** ([#243](https://github.com/zifeo/lade/pull/243)): the Docker workflow waited only for the x86_64 archive, while the image also fetches the aarch64 archive and both `.sha256` files, so the arm64 build could start before its assets were uploaded. It now waits for all four.

[0.20.2]: https://github.com/zifeo/lade/compare/v0.20.1...v0.20.2

## [0.20.1] - 2026-11-02

### Upgrading from 0.20.0

- A repo that committed a Lade hook in `.claude/settings.json` keeps it: `lade setup` and `lade hook enable --harness claude` no longer move it to `settings.local.json`. If 0.20.0 moved it, put it back in `.claude/settings.json` and run `lade setup` again ([#241](https://github.com/zifeo/lade/pull/241)).

### Added

- **Required Lade on Claude Code** ([#241](https://github.com/zifeo/lade/pull/241)): a Lade hook in the committed `.claude/settings.json` is the repo's requirement. `lade setup` and `lade hook enable --harness claude` copy it verbatim into `.claude/settings.local.json` for sessions started in a subdirectory, with the same command so Claude runs it once, and `onFailure` included: Claude runs the local copy's fields, so a copy without `"onFailure": "block"` would turn the block off. With `"onFailure": "block"`, a missing or failing Lade blocks the command instead of running it without Lade. Disable and teardown leave the committed hook and say so. `lade status` adds a `committed` row (`blocking`, `not blocking`, or `none`) and JSON `hooks.pretool.claude.committed` (`path`, `present`, `blocking`), and flags a local copy that is missing or differs. See the [README](https://github.com/zifeo/lade/blob/v0.20.1/README.md#require-lade-on-claude-code).
- **`lade eval --ttl`** ([#241](https://github.com/zifeo/lade/pull/241)): `lade eval --ttl 5m <uri>` keeps the value in the hub for this cwd, with the format, the 24h limit, `off`, and the `max_cache` cap of a rule's `ttl:`. `lade ttl` lists the row under the URI, and `lade ttl forget <uri>` drops it. A hit has `cached: true` in the diary. Without `--ttl`, eval never uses the hub. See [docs/cache.md](https://github.com/zifeo/lade/blob/v0.20.1/docs/cache.md#lade-eval---ttl).

### Fixed

- **Committed Claude hook** ([#241](https://github.com/zifeo/lade/pull/241)): enable and setup no longer strip the Lade hook from the committed `.claude/settings.json`, and `lade status` no longer flags it.

[0.20.1]: https://github.com/zifeo/lade/compare/v0.20.0...v0.20.1

## [0.20.0] - 2026-10-31

Since 0.19.2, a hub process keeps hydrated secrets and tunnels in RAM, so commands in a row share one fetch and one tunnel, and a failed secret or tunnel cancels the command instead of running it without Lade. See [docs/cache.md](https://github.com/zifeo/lade/blob/v0.20.0/docs/cache.md) and [docs/tunnels.md](https://github.com/zifeo/lade/blob/v0.20.0/docs/tunnels.md).

### Upgrading from 0.19.2

- Rename a rule's `silence: true` to `silent: true`. The old key is ignored ([#224](https://github.com/zifeo/lade/pull/224)).
- `lade hook enable/disable --scope user` is now `--global`, and `--scope` fails ([#225](https://github.com/zifeo/lade/pull/225)).
- Run `lade hook enable` again in each repo. Without `--global` the pre-tool hook goes at the git root and needs a git repo. Claude Code's repo hook moves to `.claude/settings.local.json` ([#228](https://github.com/zifeo/lade/pull/228), [#231](https://github.com/zifeo/lade/pull/231)).
- A failed secret, tunnel, pin, ticket, or env conflict cancels the command, in pre-exec too. Only a human pressing Enter within 5 s runs it without Lade ([#227](https://github.com/zifeo/lade/pull/227), [#228](https://github.com/zifeo/lade/pull/228), [#231](https://github.com/zifeo/lade/pull/231)).
- A binding exported to the env must be a valid env var name, so `DB-PASS` fails. A binding written to a file keeps any name ([#227](https://github.com/zifeo/lade/pull/227)).
- Shell secrets (`sh://`, `bash://`, `zsh://`, `fish://`) and Vault time out after 10 s, was 30 s. A failing shell secret is an error, not its stdout ([#230](https://github.com/zifeo/lade/pull/230)).
- `LADE_SHELL` and `SHELL` are no longer read. A task runner's `lade inject` runs its line in `sh` ([#231](https://github.com/zifeo/lade/pull/231)).
- No home directory is an error. Set `HOME`, or `LADE_CACHE_DIR` ([#227](https://github.com/zifeo/lade/pull/227)).
- On macOS, a `cargo install` caches no secret until it is signed with `codesign --force --sign - --options runtime "$(command -v lade)"`. Release binaries and `scripts/install-local.sh` are signed ([#231](https://github.com/zifeo/lade/pull/231)).
- After `lade upgrade`, reload the wrap in each open terminal (`eval "$(lade on)"` on zsh) ([#222](https://github.com/zifeo/lade/pull/222)).
- `lade-sdk`: `hydrate` is now `hydrate_many`, `Provider` requires `timeout()`, and `network::build_command` takes a `Listen`. See **lade-sdk** under Changed ([#227](https://github.com/zifeo/lade/pull/227), [#229](https://github.com/zifeo/lade/pull/229), [#230](https://github.com/zifeo/lade/pull/230)).

### Added

- **Secret cache** ([#223](https://github.com/zifeo/lade/pull/223), [#224](https://github.com/zifeo/lade/pull/224), [#225](https://github.com/zifeo/lade/pull/225), [#227](https://github.com/zifeo/lade/pull/227)): a hub process keeps hydrated values in RAM for a rule body, so `terraform plan` then `terraform apply` share one fetch. Every URI a provider resolves (vault, op, file, age, sops, cloud) is cached 5m by default, which also skips a repeated Touch ID or key touch for 5m, agents included. Shell URIs are cached only when the body sets `ttl:` or the cwd has a window. `ttl:` on the rule's `.` is `off` or up to 24h. Rows are keyed by working directory, so each worktree has its own. `lade ttl` lists this cwd's key names, yaml path, and time left (`--global`: every row, `--json`). `lade ttl forget KEY` drops one row. With no key it stops the hub and every tunnel. `lade ttl set 2h` / `unset` marks a window on this cwd and its parents and children. `lade log prune --hub` is an alias of `forget`. Progress marks `(c)` cached, `(o)` overridden, `(u)` unset. A TTL keeps counting while the machine sleeps. After 1h with no request, a hub with no cached secret, ticket, window, or tunnel exits. See [docs/cache.md](https://github.com/zifeo/lade/blob/v0.20.0/docs/cache.md).
- **Who may read the cache** ([#231](https://github.com/zifeo/lade/pull/231)): values cross the socket and sit in the hub's RAM in plaintext. The hub serves only its own binary: on macOS the kernel checks the client's cdhash through its audit token, on Linux its executable. It caches secrets only where no other process of the user can read its memory: on Linux, where the hub makes itself not dumpable, and on macOS for a binary signed with hardened runtime. Release binaries are, ad hoc, with no Apple account, and so is `scripts/install-local.sh`. A plain `cargo install` caches once signed with `codesign --force --sign - --options runtime "$(command -v lade)"`. No step needs `sudo`. `lade status` says which applies. See [docs/cache.md](https://github.com/zifeo/lade/blob/v0.20.0/docs/cache.md#memory-guard).
- **`max_cache`** ([#230](https://github.com/zifeo/lade/pull/230)): a field in `config.json` caps every secret and tunnel ttl, and every window: `"1h"`, or `"0"` to turn the cache off, up to 24h. Any change drops every cached secret and stops every idle tunnel. An invalid value turns the cache off, and `lade status` reports it with `ok: false`. `lade ttl` shows a window the cap shortens (`8h, capped to 1h by max_cache`), and `lade ttl --json` adds `max_cache_ms`.
- **Persistent tunnels** ([#227](https://github.com/zifeo/lade/pull/227)): `ttl:` on a rule's `.`, or a `lade ttl set` window, keeps its tunnels that long after the last command that used them. The next command to the same target reuses them. Tunnels have no default ttl. `lade ttl` lists them, `lade ttl forget KEY` stops one.
- **Hydrate timing** ([#224](https://github.com/zifeo/lade/pull/224), [#230](https://github.com/zifeo/lade/pull/230), [#231](https://github.com/zifeo/lade/pull/231)): `LADE_LOG=lade::timing=info` (or `-vv`) logs how long the hub lookup, each provider, the hub store, tunnels, warnings, the ticket, and the start of the command took.
- **Help examples** ([#223](https://github.com/zifeo/lade/pull/223)): `lade --help` and each command's `--help` end with examples. The root help sums up the cache ttl and the progress marks.
- **Cached diary rows** ([#223](https://github.com/zifeo/lade/pull/223)): a binding served from the hub has `cached: true` in its diary row.
- **age plugin post-quantum keys** ([#226](https://github.com/zifeo/lade/pull/226)): `age-plugin-lade` wraps and unwraps with Go age 1.3 keys (`age1pq1`, `AGE-SECRET-KEY-PQ-1`) through `age-plugin-pq` on `PATH`. The age 1.3.2 release and mise ship it. Homebrew's `age` does not. This bridge goes away when rage 0.13 supports these keys.

### Changed

- **Every tunnel runs in the hub** ([#225](https://github.com/zifeo/lade/pull/225), [#227](https://github.com/zifeo/lade/pull/227), [#231](https://github.com/zifeo/lade/pull/231)): for pre-exec, inject, pre-tool, and MCP alike, and the hub restarts a provider that exits. A command fails when the hub cannot start. Two commands on the same target share one provider, started with the environment of the first (`KUBECONFIG`, tsh identity, ssh agent). A reinstall or `lade upgrade` stops the old hub within a minute, and the tunnels of commands still running with it. A binary not named `lade` runs no tunnel. A pre-exec tunnel gets 60 s to start, was 20 s. See [docs/tunnels.md](https://github.com/zifeo/lade/blob/v0.20.0/docs/tunnels.md).
- **A failure cancels the command** ([#227](https://github.com/zifeo/lade/pull/227), [#228](https://github.com/zifeo/lade/pull/228), [#231](https://github.com/zifeo/lade/pull/231)): a failed secret or tunnel cancels it: a human at a terminal gets 5 s to press Enter and run it without Lade, which writes no diary row. Any other `lade set` failure (the user, a ticket, an env conflict, a mise pin that cannot install) cancels it with no such choice. No terminal, no answer, or Ctrl-C cancels it, in pre-exec too, where the command used to run anyway after 5 s. In pre-exec, the shell gets an empty `PATH` for that one command and prints `Lade cancelled <command>.` macOS's `/bin/bash` 3.2 prints its own `command not found`. A command typed with its full path still runs. Ctrl-C while Lade connects cancels the command in fish too, which used to run it.
- **The shell is always the one that started Lade** ([#231](https://github.com/zifeo/lade/pull/231)): `lade on` no longer exports `LADE_SHELL`, and Lade no longer reads it, nor `SHELL`: inherited, both name the terminal's shell, not the one running the line. A direct `lade inject` with no shell as parent, such as one a task runner (make, npm scripts, just) execs through `sh -c`, runs its line in `sh`. See [docs/protocol.md](https://github.com/zifeo/lade/blob/v0.20.0/docs/protocol.md#shell).
- **What an agent reads** ([#231](https://github.com/zifeo/lade/pull/231)): an agent's stderr holds only what it needs to act, as one `lade:` line each: nothing when secrets load, the cause of a failed provider or tunnel and that the command did not run, a warning, a withheld disclaimer, and, at most hourly when the wrap uses the hub, a new release or hooks to fix with `Tell the human:`. No box, colour, progress, or keyboard advice. A disclaimer no longer gives an agent the approve code: only a human approves, from a terminal. The hourly check also rewrites stale hooks for agent-only users. See [docs/cli.md](https://github.com/zifeo/lade/blob/v0.20.0/docs/cli.md#what-an-agent-reads).
- **Pre-tool rewrite** ([#224](https://github.com/zifeo/lade/pull/224), [#231](https://github.com/zifeo/lade/pull/231)): a match rewrites to `lade --pretool=<id> '…' && true`, so bash and zsh keep the harness shell. The hook peels `lade inject`, `lade --`, and `lade <cmd>` to the inner command; no match rewrites to it. Leading `cd <dir> &&` segments set the directory whose yaml the hook reads and are left out of the line the rules see, so `^tofu` matches `cd infra && tofu apply`. Pre-exec `set` and a direct `inject` read the same directory and line. A ticket that cannot be written still wraps the command, as `lade --pretool -- '…' && true`. See [docs/protocol.md](https://github.com/zifeo/lade/blob/v0.20.0/docs/protocol.md).
- **`log:` follows the audience** ([#224](https://github.com/zifeo/lade/pull/224)): with no rule matched, the walk's last explicit `log` applies only when its rule applies to this audience (`when:`).
- **Rule `silent: true`** ([#224](https://github.com/zifeo/lade/pull/224)): replaces `silence: true`, which is now ignored. Breaking: rename the key. It hides that rule's progress line in a terminal.
- **`lade hook enable/disable`** ([#225](https://github.com/zifeo/lade/pull/225), [#228](https://github.com/zifeo/lade/pull/228), [#231](https://github.com/zifeo/lade/pull/231)): `--global` replaces `--scope user`, and `--scope` now fails. With no flag the hook goes at the root of the git repo, and outside one the pre-tool hook is skipped. A repo hook and a home hook for the same harness are refused together. Claude Code's repo hook goes in `.claude/settings.local.json`, which Claude reads from the git root even when it starts in a subdirectory; it reads `.claude/settings.json` only in the directory it starts in. Enable moves a Lade hook out of `settings.json`, and `lade status` flags one left there.
- **Release check and notices** ([#225](https://github.com/zifeo/lade/pull/225), [#231](https://github.com/zifeo/lade/pull/231)): the hub checks GitHub at most once a day, started by `lade set` in a human terminal for a command that uses the hub, and keeps the result in RAM. Such a command gets at most one box an hour: a new release, or pre-tool hooks that differ from what this Lade writes, are not valid JSON, or use the wrong OpenCode API. That check also rewrites hooks a newer Lade changed. A pre-tool wrap that uses the hub gets the same slot. Starting `opencode`, `claude`, `codex`, `cursor-agent`, or `agent` checks that harness's hooks every time. `lade status`, `setup`, and `update` read the hub's last result and never call GitHub themselves.
- **`lade status` layout** ([#223](https://github.com/zifeo/lade/pull/223), [#225](https://github.com/zifeo/lade/pull/225), [#230](https://github.com/zifeo/lade/pull/230), [#231](https://github.com/zifeo/lade/pull/231)): aligned sections, and tables for pre-tool hooks, pinned tools, and providers (with each timeout). A Hub section shows its pid, the `max_cache` in force, whether the cache is on and what guards it, key, tunnel, and ticket counts, this cwd's window, key names, and tunnels. It lists the same hook notices as the hourly box. `--json` adds `hub` (`state`, `pid`, `secrets`, `tickets`, `window`, `keys`, `key_count`, `tunnels`, `max_cache_ms`, `memory`), `max_cache`, `max_cache_ms`, and `max_cache_error` to `global_config`, and `timeout_s` to each provider. `hooks.preexec` is `null` when no shell started Lade. A failed GitHub check no longer makes it exit 1.
- **`config.json`** ([#225](https://github.com/zifeo/lade/pull/225), [#230](https://github.com/zifeo/lade/pull/230)): holds `user` and `max_cache`. Keys older Lade binaries still read are written back untouched.
- **`tsh://` app tunnels** ([#227](https://github.com/zifeo/lade/pull/227)): `tsh proxy app` picks its own port and prints it, like `kubectl port-forward`, so no other process can take the port between Lade choosing it and tsh binding it.
- **`ssh://` tunnels** ([#227](https://github.com/zifeo/lade/pull/227)): a jump without a port takes it from `~/.ssh/config` instead of `-p 22`. Lade runs its own connection (`ControlPath=none`) with `ServerAliveInterval=15`, so a dead link exits and restarts instead of hanging.
- **MCP startup** ([#228](https://github.com/zifeo/lade/pull/228)): a server that exits before `initialize` is restarted for 60 s, then Lade gives up with a box.
- **No home directory** ([#227](https://github.com/zifeo/lade/pull/227)): stops Lade with a box instead of caching in `.lade-cache` under the current directory.
- **`lade upgrade`** ([#222](https://github.com/zifeo/lade/pull/222)): after a successful update, a box says this terminal still has the previous wrap and prints the reload command (`eval "$(lade on)"` on zsh).
- **OpenCode plugin** ([#225](https://github.com/zifeo/lade/pull/225)): Lade writes the 1.x plugin or the 2.x one (`export default { id, setup }`, `bash` and `shell` tools) from `opencode --version`, and fails when `opencode` is not on PATH. Refresh keeps the API of the file, so a shared repo plugin does not flip between teammates. A plugin edited by hand is reported, not rewritten. Lade 0.18 to 0.19.2 leave the 2.x plugin alone.
- **`lade bench`** ([#223](https://github.com/zifeo/lade/pull/223)): hidden from `--help`.
- **lade-sdk** ([#227](https://github.com/zifeo/lade/pull/227), [#229](https://github.com/zifeo/lade/pull/229), [#230](https://github.com/zifeo/lade/pull/230), [#231](https://github.com/zifeo/lade/pull/231)): `hydrate` is now `hydrate_many`, which returns a `Hydrated`. `hydrate_one` and `hydrate_with_maskable` return an error instead of panicking on a missing value. `Provider` requires `timeout()`, and provider CLIs run in their own process group, killed on timeout. The `mcp` and `network` features are on by default. `network::build_command` takes a kube context and a `Listen`, and `ProviderSpec::Ssh`'s `jump_port` is an `Option<u16>`. New: `Providers::claimed_by`, `Listen`, `ListenKind`, `listen_kind`, `kube_context`, `terminal_lent`, and `terminal_hooks`. Breaking for SDK users.

### Fixed

- **Pre-tool hooks in a subdirectory** ([#231](https://github.com/zifeo/lade/pull/231)): the hook read the yaml of its own directory, so a `lade.yml` below it never loaded. With a `.` rule that injects, even `cd sub` was wrapped and moved only Lade's child, so the harness shell stayed put. The hook now starts at the payload's working directory (`cwd`, Cursor `working_directory`, Codex `workdir`) and follows leading `cd <dir> &&` segments. The wrap reads the same directory for pins, the cache, and the diary. A bare `cd`, `pushd`, or `popd` to a literal path is never wrapped.
- **Pre-tool commands in the wrong shell** ([#231](https://github.com/zifeo/lade/pull/231)): a harness started from a terminal with `lade on` inherited its `LADE_SHELL`, so a fish terminal ran every wrapped bash or zsh command in fish and broke it (`for … do … done`, `>` redirections, `--include=*.rs`). A pre-tool run now uses the shell that started Lade, and fails with a box when that is no shell.
- **Leaked tickets** ([#231](https://github.com/zifeo/lade/pull/231)): a pre-tool ticket stayed on disk when the harness denied the command, another hook blocked it, or Lade was killed, and a long command held its own until it ended. The wrap deletes its ticket once read, and each new pre-tool ticket sweeps those nobody read within an hour.
- **Assignments in a pre-tool line** ([#231](https://github.com/zifeo/lade/pull/231)): a leading `d=$(getconf X)` or `T="a b"; cmd` was cut at its first space and moved in front of the rewrite, which broke the line. A leading assignment moves only when its value is plain and a command follows it; `T=/tmp/x && cd $T` stays inside the wrap.
- **Faster wraps** ([#231](https://github.com/zifeo/lade/pull/231)): a wrap starts the shell by its path on `PATH`. By name, the whole Lade process was forked first, 20 to 30 ms under load. The diary row is written once the command has started, on a connection opened while it got ready. See [docs/observability.md](https://github.com/zifeo/lade/blob/v0.20.0/docs/observability.md).
- **Lost end of output on Linux** ([#231](https://github.com/zifeo/lade/pull/231)): in a terminal, a command run with secrets lost its last bytes, up to the length of the longest secret. The pty answers `EIO` once the command exits, and Lade dropped what it held back to redact a secret cut across two reads.
- **Ctrl-C with secrets** ([#228](https://github.com/zifeo/lade/pull/228)): a command whose output Lade redacts ran with the terminal in raw mode, so Ctrl-C reached it as a key, not an interrupt, and a hung apply did not stop. Ctrl-C now interrupts it.
- **Corrupted snapshot on `lade unset`** ([#228](https://github.com/zifeo/lade/pull/228)): a `LADE_RESTORE` that could not be decoded made `lade unset` exit before erasing anything, so the secrets stayed in the shell. It now unsets the ticket's secret keys and Lade's own variables, then exits 1.
- **MCP verb rows** ([#231](https://github.com/zifeo/lade/pull/231)): the hook of an MCP call looked through the whole diary for the other hook of the same call, under the write lock (1.3 s on 120,000 rows). It now looks at the last 5 minutes.
- **Provider timeout** ([#230](https://github.com/zifeo/lade/pull/230), [#231](https://github.com/zifeo/lade/pull/231)): a provider that never answered, such as `op` waiting on a locked 1Password app, hung the command forever. Every secret provider, the `lade add` lookups, and the `kubectl` and `tsh` lookups of a tunnel now answer within 10 s or fail with an error that names the provider. The CLI runs in its own process group, and a timeout kills the whole group, so an `op` under `sh://` dies too. At a terminal, Lade lends it the terminal while it runs, so it can still ask (`bw unlock`, an MFA code, `sh://read`). 1Password, age, and SOPS get 30 s for Touch ID or a key touch. Shell secrets and Vault drop from 30 s to 10 s.
- **Failing shell secrets** ([#230](https://github.com/zifeo/lade/pull/230)): an `sh://`, `bash://`, `zsh://`, or `fish://` command that exited non-zero gave its stdout, often empty, as the value. It now fails with the command's stderr, never its stdout, which may hold the secret.
- **Nested vault paths** ([#228](https://github.com/zifeo/lade/pull/228)): `vault://host/mount/a/b/field` read key `a` and field `b`. The key is now every segment between the mount and the field (`a/b`).
- **1Password service account** ([#228](https://github.com/zifeo/lade/pull/228)): with `1password_service_account` on rules at two levels, a pre-exec or pre-tool command fetched every secret with the last one. Each secret now uses its own rule's account, as `lade inject` did.
- **1Password fallback** ([#230](https://github.com/zifeo/lade/pull/230)): any `op inject` failure, a locked app or a missing vault included, fell back to one `op item get` per secret behind a warning that blamed a `&` in a name. Only a reference `op inject` cannot parse falls back now. Any other failure shows op's own error.
- **False tampered diary** ([#230](https://github.com/zifeo/lade/pull/230)): `lade log` could report `chain_head does not match the last row` when a command wrote to the diary during the check. The rows and the head are now read in one snapshot.
- **Secrets in debug logs** ([#230](https://github.com/zifeo/lade/pull/230)): `-vvv` printed resolved 1Password, Passbolt, Doppler, and Infisical values in clear text. Those lines are gone.
- **Raw values with a scheme** ([#230](https://github.com/zifeo/lade/pull/230)): a value like `https://…` or `postgres://…` showed a `connecting` line as if fetched and spun until the slowest provider of its batch answered. It is raw now, like any value no provider claims.
- **fish quoting** ([#227](https://github.com/zifeo/lade/pull/227)): a value with a `\` broke the code `lade set` and `lade unset` print for fish, and a value ending in `\'` could run commands when the hook sourced it. fish now gets `\\` and `\'`.
- **Binding names** ([#227](https://github.com/zifeo/lade/pull/227)): a binding exported to the env must be a valid env var name (letters, digits, `_`, not starting with a digit). A name like `X;touch f` was pasted into the shell code the hook evals. A binding written to a file keeps any field name.
- **Panics** ([#227](https://github.com/zifeo/lade/pull/227), [#228](https://github.com/zifeo/lade/pull/228), [#229](https://github.com/zifeo/lade/pull/229)): a huge `ttl:` or `--since` duration, an `op://`, `passbolt://`, or `doppler://` URI without a host, a key missing from a Doppler or Passbolt answer, a bad `%` escape in a `file://` path, and a rule `file:` path with no extension now fail with an error instead of crashing. A missing parent folder of a `file:` path is created.
- **Tunnel start errors** ([#227](https://github.com/zifeo/lade/pull/227)): a provider that exits at once, such as `tsh` when logged out, reported an empty "timeout waiting for the tunnel to listen". It now fails with the provider's own output.
- **Tunnel port clash** ([#227](https://github.com/zifeo/lade/pull/227), [#228](https://github.com/zifeo/lade/pull/228)): two commands on one fixed local port shared the first tunnel. The second reported ready by connecting to the first, and reached the first one's target, for example a stg apply reaching the prd database. Lade now binds the port itself and relays to the provider. A second target waits up to 10 min for the first command to end, and a tunnel kept only by its ttl gives the port up at once. A port another program holds, or another Lade binary, is refused with a box. A fixed port counts as held when `0.0.0.0`, `::`, `127.0.0.1`, or `::1` is taken on it, since macOS lets `127.0.0.1:P` bind while `0.0.0.0:P` listens. `kubefwd` binds its own port: Lade checks it is free, and counts the tunnel ready only when kubefwd itself listens on it.
- **Tunnel restarts** ([#227](https://github.com/zifeo/lade/pull/227)): a provider that exited more than 60 s after the tunnel started was never restarted. Each restart now gets a full 60 s, and a helper the provider left behind (a `ProxyCommand`) no longer blocks it.
- **Tunnel cleanup** ([#227](https://github.com/zifeo/lade/pull/227), [#228](https://github.com/zifeo/lade/pull/228)): when one tunnel failed, the others still starting outlived the command. They now stop at the first error. Ctrl-C, `kill`, or closing the terminal while tunnels connect stops them before Lade exits, and so does a `tsh kube login` still waiting. A pre-exec tunnel stopped only when `lade unset` ran, so closing the terminal mid-command left it running. The hub now stops it within a second of the shell exiting, unless a ttl keeps it. A provider whose helpers ignore `SIGTERM` is killed with its whole process group. A `kubectl`, `ssh`, or `tsh` whose Lade or hub was killed (`SIGKILL`, crash) is stopped by a guard process instead of running on.
- **Pins in the wrap** ([#226](https://github.com/zifeo/lade/pull/226)): a `fish` or `zsh` mise shim on `PATH` removed every pinned CLI from `PATH` before a wrapped command or a `fish://` / `zsh://` / `bash://` / `sh://` snippet ran. The script now sets `PATH` again first.
- **Pinned CLI folder** ([#226](https://github.com/zifeo/lade/pull/226)): a release that unpacks to a folder named like its binary (age: `age/age`) put that folder's parent on `PATH`, where no binary lives. A pin now needs a file, not a folder.
- **age plugin labels** ([#226](https://github.com/zifeo/lade/pull/226)): `age-plugin-lade` reports the labels of the keys it hydrates. age now refuses to mix a post-quantum Lade key (`age1tagpq1`, `age1pq1`) with a classic recipient, and accepts it next to a native post-quantum one.
- **age plugin identities** ([#226](https://github.com/zifeo/lade/pull/226)): an `AGE-PLUGIN-` line anywhere in a hydrated value is refused, not only on the first line, so the plugin cannot call itself.
- **OS user** ([#223](https://github.com/zifeo/lade/pull/223)): when `config.json` has no user, per-user yaml maps fall back to `$USER` / `$USERNAME`.
- **Shell progress** ([#224](https://github.com/zifeo/lade/pull/224)): `sh://` shows `sh: KEY`, like `File: KEY`, not the command text. Each provider line gets its own clock and turns ✔ when that group finishes, not when the whole hydrate returns.
- **Shell wrap** ([#224](https://github.com/zifeo/lade/pull/224)): `lade hook enable --shell` writes `lade on`, the PATH name, not the install path. A later mise or cargo bin is picked up on the next shell.

[0.20.0]: https://github.com/zifeo/lade/compare/v0.19.2...v0.20.0

## [0.19.2] - 2026-10-03

### Fixed

- **Project mise.toml** ([#220](https://github.com/zifeo/lade/pull/220)): when a repo already has a `mise.toml`, implied CLIs use the in-range row as written. A yaml pin still wins. A missing tool is added with `mise use`. Lock is the nearest `mise.lock`. A leftover `lade.lock` is unread.
- **Release latest:** the mark-latest job checks out the repo before `gh release edit`.
- **Release cache:** cross builds no longer reuse a broken target dir.

[0.19.2]: https://github.com/zifeo/lade/compare/v0.19.1...v0.19.2

## [0.19.1] - 2026-09-29

### Fixed

- **mise ranges** ([#212](https://github.com/zifeo/lade/pull/212)): a range is not passed to `mise latest`, `mise install`, or `mise lock`. mise 2026.9.15 rejects a range on aqua, github, npm, pipx, and vfox, prints nothing, and exits 0. A range already stored in the project `mise.toml` is left out of the lock request. Setup lists versions with `mise ls-remote` and installs the highest match. `aqua:1password/cli` still has no listing, so the implied `op` pin installs 2.39.0. Doppler, Infisical, Azure CLI, and gcloud use GitHub releases, `pipx` (`github` on Windows), and the gcloud vfox plugin.
- **Release archives:** `age-plugin-lade` is compiled into the release archives. Packaging failed when the release build only compiled `lade`.
- **Release notes** ([#211](https://github.com/zifeo/lade/pull/211)): the tag workflow publishes the changelog section as the GitHub release body. A re-run leaves existing notes and assets in place.

[0.19.1]: https://github.com/zifeo/lade/compare/v0.19.0...v0.19.1

## [0.19.0] - 2026-09-25

Since 0.18.0, a repo gets its CLIs from mise in one of two ways.

- **Native mise.** A committed `mise.toml` or `mise.lock` is the plane (not `$HOME`, unless the yaml is there). `mise.local.toml` is not a plane. `lade setup` extends that toml and that lock. It does not also write `lade.lock`.
- **No native mise.** Explicit `mise://` pins and implied pins (a URI such as `op://` locks `op` without a yaml pin) go to one `lade.lock` at the git root. `ssh://` stays the OpenSSH binary already on `PATH`. `vault://` still hydrates over HTTP and also locks the Vault CLI.

Installs live in Lade's cache. Shims are not placed on the interactive `PATH`. A `.` pin applies to every matching command. `zsh`, `fish`, and `bash` on a catch-all rule inject only when that shell is the command.

### Added

- **mise pins** ([#205](https://github.com/zifeo/lade/pull/205), [#207](https://github.com/zifeo/lade/pull/207), [#209](https://github.com/zifeo/lade/pull/209)): `mise://backend/package@version` on a matched rule prepends that install for the command. A miss installs from the lock in an isolated temp dir, then refuses if the binary is still missing. Homebrew is not the pin. `lade setup` installs the lock. `lade update` re-resolves implied and ranged pins. `lade setup --unlock` ignores the lock once. `mise://…@latest` is written back as the resolved version.
- **Diary chain**: each `events.db` row is HMAC-SHA256 of the previous hash plus the payload. The salt is compiled into this Lade version. `lade log verify` walks the chain and exits non-zero on a break. `lade log` and `lade usage` still print, and say how many rows verify before and after the bad row. `lade log share` reseals the redacted snapshot. `lade log prune` starts a new epoch on the rows that remain. Tamper-evident, not tamper-proof.
- **Bitwarden** ([#204](https://github.com/zifeo/lade/pull/204)): `bw://ITEM/FIELD` uses the Bitwarden CLI and one `bw list items` per resolve. `password` is the default field.
- **lade.yaml version** ([#207](https://github.com/zifeo/lade/pull/207)): optional first key `: >=0.18.0`. Below the range, Lade refuses and shows the box. An empty command regex is not a rule. Use `.` to match every command. Edit `:` by hand.
- **age plugin** ([#203](https://github.com/zifeo/lade/pull/203)): `age-plugin-lade` is its own crate. It speaks C2SP and execs `lade eval` (sibling, `PATH`, or `LADE_BIN`). The release tarball, installer, and image ship both files. age and rage resolve a Lade URI the same way `lade eval` does. `lade status` reports whether the plugin is next to `lade` or on `PATH`. A miss does not flip `ok`.

### Changed

- **`lade setup` / `lade teardown`** ([#207](https://github.com/zifeo/lade/pull/207)): replace `install` / `uninstall`. Setup is this git repo. The shell wrap is written only the first time this machine has no pre-exec. Later, a missing wrap is `lade hook enable --shell`. `CI` set skips the wrap. Teardown does not remove it. `--harness` replaces `--cursor` / `--claude` / `--codex` / `--opencode`. Enter on the harness prompt installs only the harnesses already on this machine. `all` installs every harness. Results use Report, not a box.
- **`lade add` / `lade remove`**: write the nearest `lade.yaml`. Add runs setup. The third family is `package`, not `bin`. Both `lade.yaml` and `lade.yml` in one directory is an error. No skill files. The README blockquote is the harness prompt.
- **mise binary**: `lade setup` uses PATH mise when it is already in range. Otherwise it installs the official binary (`$MISE_DATA_DIR/bin/mise`, else `~/.local/share/mise/bin/mise`). There is no second copy under Lade's data dir. Inject does not fetch mise.
- **Providers**: Azure Key Vault URIs use `azurekv://`. Infisical hydrates through the Infisical CLI again, so a desktop `infisical login` is enough. Vault hydrate is HTTP KV v2 (`VAULT_TOKEN`, `LADE_VAULT_TOKEN`, or `~/.vault-token`). Secret and tunnel CLIs share one spec table. User-facing tunnel errors say tunnel.

### Removed

- **APM package** (`apm.yml`, `.apm/skills/lade`, `agent-setup.sh`). Hooks are written by the binary.

### Fixed

- **Pin identity**: `op` (`aqua/1password/cli`) and `doppler` (`aqua/DopplerHQ/cli`) no longer collapse into one pin because both packages end in `cli`. On a native `mise.toml`, a bin name that is not the package name is stored as the mise backend id, so the next `lade update` still locks that package.
- **Login shells** ([#209](https://github.com/zifeo/lade/pull/209)): `zsh`, `fish`, and `bash` on a catch-all rule do not replace `/bin/zsh`. They inject only when the wrapped command is that shell.
- **Empty match** ([#206](https://github.com/zifeo/lade/pull/206)): a match with nothing to inject does not wrap.
- **`lade upgrade`**: if `age-plugin-lade` is missing beside `lade`, the next upgrade installs it even when Lade is already current.
- **Installer during a release**: GitHub `latest` stays on the previous tag until the binary assets are uploaded.
- **Diary first open**: two processes creating `events.db` no longer drop a row when one sees a half-finished schema.
- **Inject with a store hit**: a pinned CLI already in `$MISE_INSTALLS_DIR` still starts when mise itself is absent. Extra env stays empty. Inject does not fetch mise.

[0.19.0]: https://github.com/zifeo/lade/compare/v0.18.0...v0.19.0

## [0.18.0] - 2026-09-07

### Added

- **Lookaround in command regexes** ([#198](https://github.com/zifeo/lade/pull/198)): `lade.yml` keys use `fancy-regex` so `(?=…)`, `(?!…)`, and other lookaround forms match. Closes #87.
- **MCP verbs and diary argv** ([#199](https://github.com/zifeo/lade/pull/199)): `tools/call` leaves a `seen` row without wrapping the verb. Storage peels argv0 from the rest so `lade log` can group by command and still print the full line. `argv` is JSONB.
- **APM package** ([#200](https://github.com/zifeo/lade/pull/200)): `apm.yml` plus `.apm/skills/lade` (link to `.agents/skills/lade/SKILL.md`). Consumers pin the GitHub tag `zifeo/lade#vX.Y.Z`. `apm.yml` `version` tracks the crate (release bump rewrites it). Hooks stay native.
- **`lade hook install` / `uninstall`** ([#200](https://github.com/zifeo/lade/pull/200)): `--scope user|project` and `--harness claude|cursor|codex|opencode`. The binary serves the repo snapshots. Merge keeps `permissions` / `model`. Codex user scope honors `CODEX_HOME`. `lade status` labels user and project (JSON `global` is the user plane) and prints `run \`lade install\`` on drift.
- **`lade install --cursor|--claude|--codex|--opencode`** ([#201](https://github.com/zifeo/lade/pull/201)): select harnesses. A git cwd defaults to this repo (hooks and skills). No git defaults to this machine. Confirm detected agents (default all). A complete default plane skips prompts. Installing the repo plane warns when machine hooks already exist (both processes still run). A stale Lade-managed file is rewritten. Unmanaged skills stay.
- **Unreadable `lade hook` payload**: invalid JSON or a preTool event with no command still allows the tool call (empty Claude/Codex stdout). stderr now says so, so a later vault or lock error is not the first clue. No-match remains silent.
- **Local command diary** ([#197](https://github.com/zifeo/lade/pull/197)): `lade log` and `lade usage` read a local SQLite WAL at `ProjectDirs` `data_local_dir()/events.db` (same library and qualifier as `config.json` on `config_local_dir()`). Recording is opt-in with `log: true` on matching `lade.yml` rules. Secret values are never stored. Default read window is 90 days. `--since` / `--until` bound it. `--limit` is an extra cap. `lade log --group command` counts commands. `lade usage` lists matched rules in this tree, most frequent first, with the file path.   `lade.yml` walk stops at `$HOME`. Queries stay on the current git root, including worktrees. `--all` reads every repo. `--path` scopes to another tree. `lade log prune --keep` is the only delete. `lade status` reports event count and a human size. `--json` keeps raw `bytes` and does not change `ok`.
- **`.when` audience detection** ([#184](https://github.com/zifeo/lade/pull/184)): `detect()` classifies every invocation as preexec, pretool, or unset. `--pretool` (global) wins, then the subcommand, then env signals when Via is empty. Leftover `LADE_VIA` is ignored. MCP and a bare `lade inject` use the same function. The same pattern can be a list of bodies with different `when`.
- **`.silence` hydration progress** ([#184](https://github.com/zifeo/lade/pull/184)): `silence: true` under `.` skips that rule's secret progress lines at hydrate time. Hydration itself is unchanged.
- **`lade bench`** ([#190](https://github.com/zifeo/lade/pull/190)): times the incompressible path (parse all `lade.yml` files and regex match) and the variable path (secret hydrate per loaded rule). Human mode prints parse/match first, then each rule as it finishes, then wall-clock `total`. Hydrates run concurrently. `--timeout` caps each rule (`5s` by default). Errors sit on the next indented line. `--json` includes `total_ms` and `timeout_ms`. Secret values are not printed. Network acquire is not run.
- **Claude-compatible preTool hosts** ([#191](https://github.com/zifeo/lade/pull/191)): `lade hook` keeps an explicit detect path for Codex and OpenCode, then rewrites with the same `updatedInput` envelope as Claude Code. `lade install` / `status` cover `~/.codex/hooks.json` and `~/.config/opencode/plugins/lade-pretool.js`.
- **Organic versus unknown via** ([#192](https://github.com/zifeo/lade/pull/192)): `detect()` treats a TTY inject with no `--pretool` and no agent signal as organic human, and a non-TTY empty via as unknown. The child never inherits `LADE_VIA`.
- **MCP stdio restart** ([#195](https://github.com/zifeo/lade/pull/195)): if the stdio child exits before the client `initialize` line is forwarded, Lade respawns it with the already hydrated env instead of calling vaults again. After `initialize`, a child exit does not restart.
- **T protocol** ([#197](https://github.com/zifeo/lade/pull/197)): first match writes `{temp}/lade-t/{id}.json`. The wrap and `lade set` hydrate from that file. No rematch. `set` writes T on every match and exports `LADE_T`. The ticket holds `via`, `network_pids`, and `pending`. Env keeps `LADE_T`, `LADE_RESTORE`, and `LADE_APPROVE`. Pretool wrap unlinks after the child. `lade unset` reads pids from T, unlinks, and clears `LADE_T`. Diary `log` is last explicit `log` on matching rules. No-match `seen` uses the last explicit `log` on the loaded walk. See `docs/protocol.md` and `docs/observability.md`.
- **Diary `agent` object**: free-form JSON on each event (`harness`, `model`, `session`, plus later keys). Hook payload wins over env. Missing or unknown fields stay absent. Empty objects are omitted.
- **`lade hook --harness`**: each installed hook names its host (`cursor`, `claude`, `codex`, `opencode`). Unknown values are ignored. Detect and ticket writes fail open so a harness change does not block the tool call.
- **Daily hook refresh**: the same 24h window as the GitHub version check rewrites already-installed hook files when the command is stale. It never creates a hook the user did not install. `lade upgrade` clears `update_check` and `self_version` so the first run of the new binary checks GitHub and refreshes those files.

### Changed

- **User-facing copy** ([#201](https://github.com/zifeo/lade/pull/201)): crates.io / README / `lade --help` lead with temporary access for one command, then gone, same wrap for humans and agents, plus which access was used. Spoken terms are pre-exec / pre-tool. Empty parse Hints dropped. README keeps one install tell; last-wins / `seen` stay in `docs/observability.md`.
- **Observability** ([#201](https://github.com/zifeo/lade/pull/201)): `docs/log.md` is `docs/observability.md`. README section matches. `lade log` / `lade usage` verbs stay.
- **Version bump** ([#201](https://github.com/zifeo/lade/pull/201)): `scripts/set-version.sh` runs `cargo set-version` and rewrites `apm.yml`. Release CI uses it. Do not write `apm.yml` from `build.rs`.
- **Tunnel providers in `lade-sdk`** ([#196](https://github.com/zifeo/lade/pull/196)): network CLI specs, kube context resolve, and command builders live with URI parse. The CLI still owns acquire, PTY, and process groups.
- **`lade install` terms** ([#201](https://github.com/zifeo/lade/pull/201)): pre-exec is this shell only (other shells are listed, not installed). pre-tool is agents, hook and skill together. One box for both jobs. `lade uninstall` uses the same default plane as install, then the other plane if that one is empty. Drift verbs are `current`, `updated`, `installed`. Paths are repo-relative or `~/…`.
- **Lade skill** ([#201](https://github.com/zifeo/lade/pull/201)): pointer only. Run the command normally. Never `lade eval`, `--no-mask`, or `lade approve`. On missing or drifted hooks, run `lade install`. On withheld access, stop. Previous official skills stay Lade-managed and refresh to this text.
- **Single rustls stack** ([#196](https://github.com/zifeo/lade/pull/196)): CLI `reqwest` and `self_update` use rustls like the SDK. Dropped vendored OpenSSL, `path-clean`, `sysinfo`, and unused zip/bzip2 codecs on `self_update`. Parent shell detect reads the parent comm on Linux/macOS when `LADE_SHELL` is unset.
- **`self_update` 1.3**: first stable crate line. GitHub tags `v9.x` are example fixtures, not crate versions. `compression-flate2` is now `compression-tar-gz`. TLS stays `native-tls` (1.0 defaulted to rustls). `lade upgrade` uses `release_tag` and `ReleaseStatus`.
- **`lade status --json` hooks object** (breaking): `hooks` is now `{ "preexec": { shell, profile, installed, inject_skips_startup_files, inject_startup_skipped }, "pretool": { cursor, claude, codex, opencode } }` with global and project paths. `ok` still depends only on preexec install, version, project config, and vault CLIs.
- **UI mode**: `Hook` is renamed `Quiet`. Interactive only when a human `inject`/`approve` has both stdin and stderr as TTYs.
- **OpenCode plugin**: `lade hook --harness opencode` takes `{ command, session_id }` and returns `{ command }`. No Claude envelope, no `OPENCODE=1`.
- **`--pretool`**: `lade hook` rewrites matching commands to `<lade> --pretool=<id> '…'` (the inject alias). The id is a 4-character T ticket. `--pretool` wins over the subcommand. Via is stored on the ticket. The child never sees `LADE_T` or `LADE_VIA`.
- **Protocol env**: `LADE_T` is the preexec pointer. `LADE_RESTORE` is the previous env. `LADE_APPROVE` is `sha256(command + window)[:5]`. `LADE_VIA`, `LADE_NETWORK_PIDS`, `LADE_PENDING`, and `LADE_DISCLAIMER_APPROVED` are no longer classifiers or messengers.
- **No stale protocol broom**: `set` / `unset` no longer emit `unset` for dropped keys. `unset` stops tunnels from the T ticket only.
- **Hook bin name**: `lade install` and match rewrites use argv[0]. `lade` stays `lade`. A path invocation (`/opt/lade install`) uses `current_exe`. Re-running `lade install` updates an existing hook that still has a path.

### Fixed

- **`.when` ignores `CURSOR_VERSION`**: Cursor sets it in human terminals, so it must not select agent rules on `inject` / `mcp`.
- **preTool envelope**: `CURSOR_VERSION` no longer wins over a `PreToolUse` payload or an explicit Codex or OpenCode detect path. Those hosts ignore Cursor's `updated_input`.
- **Already-injected hook rewrite**: stamp `--pretool` when the command is already `lade inject` or `lade --pretool` without that flag, so `.when: agent` still matches. Older `--via=pretool` and `LADE_VIA=pretool` prefixes still count as stamped.
- **`lade status` project preTool paths** walk toward `$HOME` and stop there, so home-level agent hook files stay in the global slot.
- **`lade status` latest version**: persist the GitHub tag from a successful daily check so `status` can show it after shell use. If the fetch failed, print when we last tried (`tried today at 14:25`, `tried yesterday at 09:05`) instead of `not checked recently`.
- **Wrap profile overwrite** ([#194](https://github.com/zifeo/lade/pull/194)): `lade inject` and `lade hook` wrap fish with `--no-config` and zsh with `-f`, and clear `$BASH_ENV`, so a user profile cannot overwrite resolved secrets after spawn. `sh://` / `fish://` / `zsh://` use the same argv. Preexec (`lade set`) still evals in the live interactive shell. `lade status` reports `inject wrap: skips startup files` and names `config.fish`, `.zshenv`, or `BASH_ENV` when present.
- **Child signals** ([#195](https://github.com/zifeo/lade/pull/195)): `lade mcp` and `lade inject` share Unix signal wrapping. Hangup is ignored. Stop signals (`INT`/`TERM`/`QUIT`) end the wrapper. `USR1`/`USR2`/`WINCH` are forwarded. MCP children get their own session and process group. Inject stays on the TTY session.
- **Diary writers** ([#201](https://github.com/zifeo/lade/pull/201)): if `to_latest` fails but `pending_migrations` is 0, the peer finished the schema and the loser still inserts. Busy wait stays 250ms.

[0.18.0]: https://github.com/zifeo/lade/compare/v0.17.2...v0.18.0

## [0.17.2] - 2026-08-13

### Fixed

- **Shell hook stall** ([#182](https://github.com/zifeo/lade/pull/182)): stamp and time out the upgrade check, export `LADE_SHELL` from `lade on` so `set` skips a full process scan, and unregister hooks without leaving empty array slots.

[0.17.2]: https://github.com/zifeo/lade/compare/v0.17.1...v0.17.2

## [0.17.1] - 2026-08-02

### Fixed

- **Network tunnel restart** ([#180](https://github.com/zifeo/lade/pull/180)): supervise command-scoped forwards and restart a provider that exits during the command, instead of leaving the local port dead.

[0.17.1]: https://github.com/zifeo/lade/compare/v0.17.0...v0.17.1

## [0.17.0] - 2026-07-31

### Added

- **`lade mcp`** ([#171](https://github.com/zifeo/lade/pull/171)): resolve the matching `lade.yml` rule for a local stdio MCP server or a remote Streamable HTTP endpoint. Public bindings become child env vars or HTTP headers. Intermediate `.NAME` bindings stay resolver-local.
- **Binding DAG** ([#171](https://github.com/zifeo/lade/pull/171)): bindings can reference each other with `$NAME` / `${NAME}` / `${.NAME}`. Ready providers resolve concurrently. Shell providers receive those values as environment variables without rewriting the script.

### Fixed

- **Teleport `tsh` URIs** ([#172](https://github.com/zifeo/lade/pull/172)): accept `/app/<name>[/<target-port>]` and `/kube_cluster/<cluster>/<namespace>/<kind>/<name>/<remote-port>`. Loopback local binds stay on `127.0.0.1`.

[0.17.0]: https://github.com/zifeo/lade/compare/v0.16.0...v0.17.0

## [0.16.0] - 2026-07-06

### Added

- **Ephemeral network providers** ([#168](https://github.com/zifeo/lade/pull/168)): command-scoped local forwards for `kubectl://`, `kubefwd://`, `tsh://`, and `ssh://` URIs. Network entries can export a dynamic local port into an environment variable or bind a fixed local port, and Lade cleans them up after `inject` exits or shell hooks run `unset`.
- **Shell command secret provider** ([#169](https://github.com/zifeo/lade/pull/169)): `sh://`, `bash://`, `zsh://`, and `fish://` URIs resolve a secret value from a command, then participate in the same masking and hydration flow as other providers.
- **Lade Cursor skill** ([#168](https://github.com/zifeo/lade/pull/168)): project skill for coding agents that need to run commands requiring secrets or temporary network access.
- **Network and shell-provider coverage** ([#168](https://github.com/zifeo/lade/pull/168), [#169](https://github.com/zifeo/lade/pull/169)): Docker/k3d integration tests, shell-provider tests, and new README demo recordings.

### Changed

- **Provider lifecycle** ([#168](https://github.com/zifeo/lade/pull/168)): secret hydration and network acquisition now share a provider registry/progress path, so shell hooks and `lade inject` acquire the same command-scoped resources before running a matched command.
- **README and architecture docs** ([#168](https://github.com/zifeo/lade/pull/168)): refreshed the product framing around command-scoped secrets, temporary files, private-network access, and AI-agent workflows; added network-provider and shell-provider references.

### Removed

- **Windows support** ([#168](https://github.com/zifeo/lade/pull/168)): Lade now targets Unix only (macOS, Linux). Ephemeral port forwarding relies on POSIX process groups/signals (`setsid`, `killpg`) and interactive masking relies on PTYs. The Windows CI matrix, Windows release asset, Windows installer branch, and Windows `setup-lade` action step were removed. Use WSL or a Linux/macOS host on Windows.

[0.16.0]: https://github.com/zifeo/lade/compare/v0.15.3...v0.16.0

## [0.15.3] - 2026-06-14

### Changed

- **"Lade loaded" message** ([#156](https://github.com/zifeo/lade/pull/156)): prints as a plain line on TTY stderr instead of a framed message-box line.
- **README demos** ([#156](https://github.com/zifeo/lade/pull/156)): terminal recordings now render with asciinema and agg instead of VHS tape files.

[0.15.3]: https://github.com/zifeo/lade/compare/v0.15.2...v0.15.3

## [0.15.2] - 2026-06-13

### Added

- **Disclaimer approval flow** ([#154](https://github.com/zifeo/lade/pull/154)): `lade approve` command to review and accept disclaimers when using shell hooks.
- **Hook short-circuit** ([#154](https://github.com/zifeo/lade/pull/154)): shell hooks now skip any command starting with `lade` to avoid recursion and unnecessary overhead.

### Changed

- **Disclaimer in hooks** ([#154](https://github.com/zifeo/lade/pull/154)): when a disclaimer is required in hook mode, Lade now withholds secrets and exports `LADE_PENDING` instead of just failing.

[0.15.2]: https://github.com/zifeo/lade/compare/v0.15.1...v0.15.2

## [0.15.1] - 2026-06-06

### Added

- **Architecture documentation** ([#152](https://github.com/zifeo/lade/pull/152)): `docs/architecture.md` overview of shell hooks, config resolution, and secret injection.

### Changed

- **Message box** ([#152](https://github.com/zifeo/lade/pull/152)): "Action" tone renamed to **Info** (blue); upgrade nudges use Info instead of Warning.
- **TTY-aware UI** ([#152](https://github.com/zifeo/lade/pull/152)): framed warnings, "Lade loaded" lines, loader-error wait, and CLI compatibility prompts only on interactive stderr; piped or non-TTY runs stay quiet.
- **Upgrade nudge** ([#152](https://github.com/zifeo/lade/pull/152)): Enter runs `lade upgrade -y` inline; prompt auto-continues after 5s; background check limited to `inject` and `set`.
- **Snooze prompts** ([#152](https://github.com/zifeo/lade/pull/152)): clearer labels and 5s timeout; Ctrl+C dismisses instead of aborting the command.
- **Command rule matching** ([#152](https://github.com/zifeo/lade/pull/152)): `RegexSet` for faster lookup when many rules are defined in `lade.yml`.

### Fixed

- **Disclaimer in non-interactive shells** ([#152](https://github.com/zifeo/lade/pull/152)): exit with a hint to use `lade inject` instead of blocking on stdin.
- **Ctrl+C on optional prompts** ([#152](https://github.com/zifeo/lade/pull/152)): snooze and upgrade nudges treat Ctrl+C as dismiss, not exit 130.
- **Upgrade after disclaimer abort** ([#152](https://github.com/zifeo/lade/pull/152)): skip upgrade prompt when the user cancelled a disclaimer.

[0.15.1]: https://github.com/zifeo/lade/compare/v0.15.0...v0.15.1

## [0.15.0] - 2026-06-06

### Added

- **Disclaimer prompts** ([#143](https://github.com/zifeo/lade/pull/143)): optional `disclaimer` in the `.` rule block shows a framed warning before `inject` / `set`; the user must type `yes` to continue (Ctrl+C aborts without injecting secrets).
- **Message box** ([#143](https://github.com/zifeo/lade/pull/143)): shared stderr UI for disclaimers, config parse errors, upgrade nudges, and CLI compatibility warnings.
- **CLI compatibility warnings** ([#150](https://github.com/zifeo/lade/pull/150)): on `inject`, `set`, and `eval`, detect vault CLIs (1Password, Doppler, Vault, Infisical, Passbolt) older than the minimum versions Lade is tested against; framed warning with install links; snooze 1h / 24h / 7d.

### Changed

- Config parse failures now render through the message box with a format hint instead of a plain error line.
- **`inject` output masking** ([#149](https://github.com/zifeo/lade/pull/149)): only applies to secrets resolved by vault/file loaders; raw-loader inline values are no longer masked (they are already visible in `lade.yml`, and masking short literals such as API version numbers broke unrelated command output).
- **Upgrade nudge** ([#150](https://github.com/zifeo/lade/pull/150)): `lade upgrade` availability message uses the message box; optional snooze (1h / 24h / 7d) like CLI warnings.
- **README** ([#149](https://github.com/zifeo/lade/pull/149)): refreshed feature demos and documentation layout.

[0.15.0]: https://github.com/zifeo/lade/compare/v0.14.4...v0.15.0

## [0.14.4] - 2026-04-23

### Fixed

- **PTY handling** ([#140](https://github.com/zifeo/lade/pull/140)): correct pseudo-terminal behavior for injected commands (interactive tools, pagers, etc.).

[0.14.4]: https://github.com/zifeo/lade/compare/v0.14.3...v0.14.4

## [0.14.3] - 2026-04-21

### Fixed

- **Duplicate secret values** ([#138](https://github.com/zifeo/lade/pull/138)): redaction and hydration when multiple variables resolve to the same value.

[0.14.3]: https://github.com/zifeo/lade/compare/v0.14.2...v0.14.3

## [0.14.2] - 2026-04-18

[0.14.2]: https://github.com/zifeo/lade/compare/v0.14.1...v0.14.2

## [0.14.1] - 2026-04-18

[0.14.1]: https://github.com/zifeo/lade/compare/v0.14.0...v0.14.1

## [0.14.0] - 2026-04-18

### Added

- **`lade eval <uri>`** ([#132](https://github.com/zifeo/lade/pull/132)): resolve a single secret URI and print the value (debugging and scripting).
- **Secret redaction on `inject`** ([#135](https://github.com/zifeo/lade/pull/135)): mask secret values in stdout/stderr with self-rehydrating bash tokens (`${VAR:-REDACTED}` by default); `--no-mask` and `--mask-format` flags.
- **Agent hooks** ([#131](https://github.com/zifeo/lade/pull/131)): `lade hook` for Cursor and Claude Code shell tool pre-hooks.
- **`LADE_LOG`** ([#133](https://github.com/zifeo/lade/pull/133)): standard `env_logger` filter syntax instead of only `-v` flags.
- **Improved config errors** ([#133](https://github.com/zifeo/lade/pull/133)): clearer messages when `lade.yml` fails to parse.

### Changed

- **Architecture refactor** ([#136](https://github.com/zifeo/lade/pull/136)): internal simplification; `lade_sdk` crate for hydration logic.

### Fixed

- **Secret names with `+`** ([#134](https://github.com/zifeo/lade/pull/134)): correct handling in vault/loader paths.

[0.14.0]: https://github.com/zifeo/lade/compare/v0.13.0...v0.14.0

## [0.13.0] - 2026-02-18

### Added

- **Per-user secrets** ([#116](https://github.com/zifeo/lade/pull/116)): map usernames to different values; `"."` as default; `lade user` subcommand.
- **1Password service account** ([#123](https://github.com/zifeo/lade/pull/123)): `1password_service_account` in `.` block resolves `OP_SERVICE_ACCOUNT_TOKEN` from any loader (including cross-vault).
- **`lade upgrade`** ([#123](https://github.com/zifeo/lade/pull/123)): self-update from GitHub releases; background update nudge on other commands.
- **Verbose 1Password errors** ([#118](https://github.com/zifeo/lade/pull/118)).

### Fixed

- **Upgrade during command** ([#117](https://github.com/zifeo/lade/pull/117)): avoid breaking the running command when a new version is detected.

[0.13.0]: https://github.com/zifeo/lade/compare/v0.12.1...v0.13.0

## [0.12.1] - 2025-06-07

### Fixed

- **Non-Unicode output** ([#110](https://github.com/zifeo/lade/pull/110)): panic when subprocess lines are not valid UTF-8.

[0.12.1]: https://github.com/zifeo/lade/compare/v0.12.0...v0.12.1

## [0.12.0] - 2025-05-19

### Added

- **Infisical nested paths** ([#106](https://github.com/zifeo/lade/pull/106)): support secrets under nested folder paths.

### Changed

- **Test scripts** ([#105](https://github.com/zifeo/lade/pull/105)): automatic `scripts/test.*` runs in CI.

[0.12.0]: https://github.com/zifeo/lade/compare/v0.11.5...v0.12.0

## [0.11.5] - 2024-10-31

[0.11.5]: https://github.com/zifeo/lade/compare/v0.11.4...v0.11.5

## [0.11.4] - 2024-10-31

[0.11.4]: https://github.com/zifeo/lade/compare/v0.11.3...v0.11.4

## [0.11.3] - 2024-08-28

[0.11.3]: https://github.com/zifeo/lade/compare/v0.11.2...v0.11.3

## [0.11.2] - 2024-05-04

[0.11.2]: https://github.com/zifeo/lade/compare/v0.11.1...v0.11.2

## [0.11.1] - 2024-04-25

[0.11.1]: https://github.com/zifeo/lade/compare/v0.11.0...v0.11.1

## [0.11.0] - 2024-04-11

### Added

- **Passbolt loader** ([#70](https://github.com/zifeo/lade/pull/70)): `passbolt://DOMAIN/RESOURCE_ID/FIELD`.

[0.11.0]: https://github.com/zifeo/lade/compare/v0.10.0...v0.11.0

## [0.10.0] - 2024-03-08

### Added

- **Vault URL decoding** ([#62](https://github.com/zifeo/lade/pull/62)): URL-decode mount/key/field segments.
- **1Password file & multiline** ([#67](https://github.com/zifeo/lade/pull/67)): file attachments and multiline fields from 1Password.

[0.10.0]: https://github.com/zifeo/lade/compare/v0.9.1...v0.10.0

## [0.9.1] - 2023-10-02

[0.9.1]: https://github.com/zifeo/lade/compare/v0.9.0...v0.9.1

## [0.9.0] - 2023-10-02

### Added

- **`lade inject`** ([#51](https://github.com/zifeo/lade/pull/51)): manual secret injection for scripts and non-interactive shells.
- **Absolute paths for file output** ([#50](https://github.com/zifeo/lade/pull/50)).

### Fixed

- **Bash on/off** ([#49](https://github.com/zifeo/lade/pull/49)): shell hook toggling in Bash.

[0.9.0]: https://github.com/zifeo/lade/compare/v0.8.1...v0.9.0

## [0.8.1] - 2023-08-10

[0.8.1]: https://github.com/zifeo/lade/compare/v0.8.0...v0.8.1

## [0.8.0] - 2023-08-03

### Added

- **Error banner** ([#42](https://github.com/zifeo/lade/pull/42)): surface vault/loader failures instead of failing silently.

[0.8.0]: https://github.com/zifeo/lade/compare/v0.7.0...v0.8.0

## [0.7.0] - 2023-06-13

### Added

- **Secrets as files** ([#36](https://github.com/zifeo/lade/pull/36)): `file` in `.` block writes YAML/JSON (and related formats) instead of env vars.

[0.7.0]: https://github.com/zifeo/lade/compare/v0.6.2...v0.7.0

## [0.6.2] - 2023-05-20

[0.6.2]: https://github.com/zifeo/lade/compare/v0.6.1...v0.6.2

## [0.6.1] - 2023-05-19

[0.6.1]: https://github.com/zifeo/lade/compare/v0.6.0...v0.6.1

## [0.6.0] - 2023-05-05

### Added

- **Shell auto-launcher** ([#31](https://github.com/zifeo/lade/pull/31)): `lade install` / `on` / `off` hooks for Fish, Bash, Zsh.
- **Whitespace in commands** ([#30](https://github.com/zifeo/lade/pull/30)): regex keys and command matching improvements.

[0.6.0]: https://github.com/zifeo/lade/compare/v0.5.5...v0.6.0

## [0.5.5] - 2023-04-21

[0.5.5]: https://github.com/zifeo/lade/compare/v0.5.4...v0.5.5

## [0.5.4] - 2023-04-18

[0.5.4]: https://github.com/zifeo/lade/compare/v0.5.3...v0.5.4

## [0.5.3] - 2023-04-06

[0.5.3]: https://github.com/zifeo/lade/compare/v0.5.2...v0.5.3

## [0.5.2] - 2023-04-04

[0.5.2]: https://github.com/zifeo/lade/compare/v0.5.1...v0.5.2

## [0.5.1] - 2023-04-04

[0.5.1]: https://github.com/zifeo/lade/compare/v0.5.0...v0.5.1

## [0.5.0] - 2023-04-02

### Added

- **File loader** ([#15](https://github.com/zifeo/lade/pull/15)): `file://` URIs with JSONPath-style queries (INI, JSON, YAML, TOML).

[0.5.0]: https://github.com/zifeo/lade/compare/v0.4.0...v0.5.0

## [0.4.0] - 2023-03-16

### Added

- **HashiCorp Vault loader** ([#13](https://github.com/zifeo/lade/pull/13)): `vault://` URIs.

[0.4.0]: https://github.com/zifeo/lade/compare/v0.3.1...v0.4.0

## [0.3.1] - 2023-03-07

[0.3.1]: https://github.com/zifeo/lade/compare/v0.3.0...v0.3.1

## [0.3.0] - 2023-03-07

[0.3.0]: https://github.com/zifeo/lade/compare/v0.2.2...v0.3.0

## [0.2.2] - 2023-03-04

[0.2.2]: https://github.com/zifeo/lade/compare/v0.2.1...v0.2.2

## [0.2.1] - 2023-02-28

[0.2.1]: https://github.com/zifeo/lade/compare/v0.2.0...v0.2.1

## [0.2.0] - 2023-02-26

[0.2.0]: https://github.com/zifeo/lade/compare/v0.1.3...v0.2.0

## [0.1.3] - 2023-02-20

[0.1.3]: https://github.com/zifeo/lade/releases/tag/v0.1.3
