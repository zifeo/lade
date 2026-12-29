#![cfg(unix)]

//! End-to-end PTY harness for `lade inject`. Allocates a pseudo-terminal,
//! spawns lade inside it with a trivial long-running child, and plays the
//! role of the terminal emulator by injecting standard terminal responses
//! on stdin:
//!
//! - OSC 11 — xterm "report background color" reply.
//! - CPR   — ECMA-48 DSR-6 cursor position reply.
//!
//! These are emitted by any TUI library that probes the terminal (tofu's
//! Go stack is one example, not a prerequisite for the bug). The assertion
//! is that those bytes, once injected on stdin, are not re-surfaced on
//! lade's stdout / visible to the user — which matches the original report:
//! `^[]11;rgb:…^[\^[[…R`.
//!
//! `nix::pty::openpty` is used directly so the test controls the slave's
//! termios explicitly. The real user-facing TTY runs in cooked mode with
//! ECHO on; that is the mode where the bug manifests.

mod harness;

const LONG_SECRET: &str = "sk-0123456789abcdef0123456789abcdef01234";

use harness::{
    CPR_MARKER, Harness, OSC_MARKER, contains, drive, run_answering, run_in, run_until_exit,
    spawn_in, spawn_lade, spawn_with, spawn_with_env, write_redactor_yml,
};
use std::os::fd::AsFd;
use tempfile::tempdir;

#[test]
fn stdin_escape_responses_do_not_echo_through_pty_path() {
    let dir = tempdir().unwrap();
    let project = dir.path();
    // A long secret must not hold a query back until echo is on again.
    write_redactor_yml(project, LONG_SECRET);

    let lade_bin = assert_cmd::cargo::cargo_bin("lade");
    let output = drive(&lade_bin, project);
    let text = String::from_utf8_lossy(&output);

    assert!(
        !contains(&output, OSC_MARKER),
        "OSC 11 response was echoed back through the PTY path; captured (lossy):\n{text}"
    );
    assert!(
        !contains(&output, CPR_MARKER),
        "CPR response was echoed back through the PTY path; captured (lossy):\n{text}"
    );
}

// Lade copies to the real TTY the modes the command sets on its output
// terminal. Once it exits, the original termios must be back; otherwise the
// user's shell is left with ECHO/ICANON off, equivalent to `stty raw`, which
// is a hard-to-diagnose regression.
#[test]
fn termios_is_restored_after_lade_exits() {
    let dir = tempdir().unwrap();
    let project = dir.path();
    write_redactor_yml(project, "x");

    let lade_bin = assert_cmd::cargo::cargo_bin("lade");
    let Harness {
        master,
        slave,
        mut child,
    } = spawn_with(
        lade_bin.as_path(),
        project,
        "printf x; stty raw -echo <&1; printf y",
    );
    let before = nix::sys::termios::tcgetattr(slave.as_fd()).unwrap();

    let status = child.wait().unwrap();
    assert!(status.success(), "lade exited with {status:?}");

    let after = nix::sys::termios::tcgetattr(slave.as_fd()).unwrap();
    drop(master);
    drop(slave);

    // macOS sets PENDIN itself on any return to line input, until the next
    // read.
    let pending = nix::sys::termios::LocalFlags::PENDIN;
    assert_eq!(
        before.local_flags - pending,
        after.local_flags - pending,
        "local_flags changed"
    );
    assert_eq!(before.input_flags, after.input_flags, "input_flags changed");
    assert_eq!(
        before.output_flags, after.output_flags,
        "output_flags changed"
    );
    assert_eq!(
        before.control_flags, after.control_flags,
        "control_flags changed"
    );
}

// A keyboard's Enter is `\r`, which the terminal turns into the `\n` a
// line read waits for: tofu's "Enter a value" reads until it comes. What is
// typed shows, as without masking.
#[test]
fn interactive_line_read_round_trips_through_pty_path() {
    let dir = tempdir().unwrap();
    let project = dir.path();
    write_redactor_yml(project, LONG_SECRET);

    let lade_bin = assert_cmd::cargo::cargo_bin("lade");
    let (captured, status) = run_until_exit(
        &lade_bin,
        project,
        "printf '> '; read -r v; printf 'got=%s\\n' \"$v\"",
        Some((b"> ", b"world\r")),
    );
    let text = String::from_utf8_lossy(&captured);

    assert!(
        status.success(),
        "lade exit status={status:?} captured:\n{text}"
    );
    assert!(
        contains(&captured, b"got=world"),
        "expected `got=world` in captured output; got (lossy):\n{text}"
    );
    assert!(
        contains(&captured, b"> world"),
        "what is typed must show; captured (lossy):\n{text}"
    );
}

// A password prompt turns echo off on stdin. A program that then sets the
// modes of its output, and puts them back, must not turn it on again.
#[test]
fn hidden_input_stays_hidden_after_a_program_restores_its_output() {
    let dir = tempdir().unwrap();
    let project = dir.path();
    write_redactor_yml(project, "x");

    let lade_bin = assert_cmd::cargo::cargo_bin("lade");
    let (captured, status) = run_until_exit(
        &lade_bin,
        project,
        "printf 'a'; stty -echo; m=$(stty -g <&2); stty raw -echo <&1; sleep 0.5; stty $m <&1; sleep 0.5; printf 'pass? '; read -r v; printf 'got=%s\\n' ${#v}",
        Some((b"pass? ", b"typed\r")),
    );
    let text = String::from_utf8_lossy(&captured);
    assert!(
        status.success(),
        "lade exit status={status:?} captured:\n{text}"
    );
    assert!(contains(&captured, b"got=5"), "captured:\n{text}");
    assert!(!contains(&captured, b"typed"), "captured:\n{text}");
}

// ncurses sets the modes of its output terminal alone, and reads keys from
// stdin: a key must reach it without Enter.
#[test]
fn a_full_screen_program_reads_a_key_without_enter() {
    let dir = tempdir().unwrap();
    let project = dir.path();
    write_redactor_yml(project, "x");

    let lade_bin = assert_cmd::cargo::cargo_bin("lade");
    let (captured, status) = run_until_exit(
        &lade_bin,
        project,
        "printf '> '; stty -icanon -echo <&1; printf 'key? '; k=$(dd bs=1 count=1 2>/dev/null); printf 'got=%s\\n' \"$k\"",
        Some((b"key? ", b"q")),
    );
    let text = String::from_utf8_lossy(&captured);
    assert!(
        status.success(),
        "lade exit status={status:?} captured:\n{text}"
    );
    assert!(contains(&captured, b"got=q"), "captured:\n{text}");
}

// Defence in depth: verify the Aho-Corasick redactor is actually spliced
// into the PTY stdout path. The selection logic is unit-tested, but
// nothing would catch a `run_pty` refactor that accidentally bypassed
// `redactor.stream` (e.g. by wiring the child's stdout straight to lade's
// stdout).
#[test]
fn secret_is_redacted_on_pty_path() {
    let dir = tempdir().unwrap();
    let project = dir.path();
    // Multi-byte secret exercises the Aho-Corasick match; trailing padding
    // in the command ensures the bytes clear the redactor's carry buffer
    // before EOF.
    let source = project.join("source.json");
    std::fs::write(&source, r#"{"token":"SUPERSECRET"}"#).unwrap();
    let source_url_path = source.to_str().unwrap().replace('\\', "/");
    std::fs::write(
        project.join("lade.yml"),
        format!(
            "\"^printf\":\n  LADE_HARNESS_SECRET: \"file://{}?query=.token\"\n",
            source_url_path
        ),
    )
    .unwrap();

    let lade_bin = assert_cmd::cargo::cargo_bin("lade");
    let (captured, status) = run_until_exit(
        &lade_bin,
        project,
        "printf 'before SUPERSECRET after %s\\n' ----------",
        None,
    );
    let text = String::from_utf8_lossy(&captured);

    assert!(status.success(), "lade exit status={status:?}");
    assert!(
        !contains(&captured, b"SUPERSECRET"),
        "raw secret leaked through PTY path; captured (lossy):\n{text}"
    );
    assert!(
        contains(&captured, b"${LADE_HARNESS_SECRET:-REDACTED}"),
        "expected redaction token in captured output; got (lossy):\n{text}"
    );
}

// A provider CLI runs in its own process group, so a timeout kills what it
// started. In a real terminal that group is in the background, where a read
// stops it: Lade lends it the terminal while it runs, so it can ask.
#[test]
fn a_provider_can_ask_on_the_terminal() {
    let dir = tempdir().unwrap();
    let project = dir.path();
    std::fs::write(
        project.join("lade.yml"),
        "\"^printf\":\n  ANSWER: 'sh://printf \"answer? \" >/dev/tty; read -r x </dev/tty; printf %s \"$x\"'\n",
    )
    .unwrap();
    let lade_bin = assert_cmd::cargo::cargo_bin("lade");
    let harness = spawn_in(&lade_bin, project, "printf 'got %s\\n' ${#ANSWER}", true);
    let (captured, status) = run_in(harness, Some((b"answer? ", b"typed\n")));
    let text = String::from_utf8_lossy(&captured);
    assert!(
        status.success(),
        "lade exit status={status:?} captured:\n{text}"
    );
    assert!(contains(&captured, b"got 5"), "captured:\n{text}");
}

// `op inject` reads its references on stdin. The terminal is lent to it all
// the same, so 1Password can ask for the account password.
#[test]
fn a_stdin_fed_provider_can_ask_on_the_terminal() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempdir().unwrap();
    let project = dir.path();
    let installs = project.join("installs");
    let bin = installs.join("op/2.31.1");
    std::fs::create_dir_all(&bin).unwrap();
    let op = bin.join("op");
    std::fs::write(
        &op,
        "#!/bin/sh\ncat >/dev/null\nprintf 'password? ' >/dev/tty\nread -r x </dev/tty\nprintf %s \"$x\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&op, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(
        project.join("lade.lock"),
        "[[tools.op]]\nversion = \"2.31.1\"\nbackend = \"aqua:1password/cli\"\n",
    )
    .unwrap();
    std::fs::write(
        project.join("lade.yml"),
        "\"^printf\":\n  ANSWER: op://my.1password.com/vault/item/field\n",
    )
    .unwrap();
    let lade_bin = assert_cmd::cargo::cargo_bin("lade");
    let harness = spawn_with_env(
        &lade_bin,
        project,
        "printf 'got %s\\n' ${#ANSWER}",
        true,
        &[("MISE_INSTALLS_DIR", &installs)],
    );
    let (captured, status) = run_in(harness, Some((b"password? ", b"typed\n")));
    let text = String::from_utf8_lossy(&captured);
    assert!(
        status.success(),
        "lade exit status={status:?} captured:\n{text}"
    );
    assert!(contains(&captured, b"got 5"), "captured:\n{text}");
}

// `0p` asks for its passphrase itself. What is typed goes from the terminal to
// `0p` alone: not on the screen, nor in an argument or a variable.
#[test]
fn zeropassword_asks_for_its_passphrase_on_the_terminal() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempdir().unwrap();
    let project = dir.path();
    let fake = project.join("0p");
    std::fs::write(
        &fake,
        "#!/bin/sh\necho \"$*\" >\"$0.args\"\nenv >\"$0.env\"\ncat >/dev/null\nstty -echo </dev/tty\nprintf 'Password  ' >/dev/tty\nread -r x </dev/tty\nstty echo </dev/tty\n[ \"$x\" = typed-passphrase ] && printf 'found'\n",
    )
    .unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(
        project.join("lade.yml"),
        "\"^printf\":\n  ANSWER: 0p://Personal/Example/password\n",
    )
    .unwrap();
    let path = std::path::PathBuf::from(format!("{}:/usr/bin:/bin", project.display()));
    let harness = spawn_with_env(
        &assert_cmd::cargo::cargo_bin("lade"),
        project,
        "printf 'got %s\\n' ${#ANSWER}",
        true,
        &[("PATH", &path)],
    );
    let (captured, status) = run_in(harness, Some((b"Password  ", b"typed-passphrase\n")));
    let text = String::from_utf8_lossy(&captured);
    assert!(status.success(), "{status:?} captured:\n{text}");
    assert!(contains(&captured, b"got 5"), "captured:\n{text}");
    assert!(!contains(&captured, b"typed-passphrase"), "{text}");
    for left in ["0p.args", "0p.env"] {
        let left = std::fs::read_to_string(project.join(left)).unwrap();
        assert!(!left.contains("typed-passphrase"), "{left}");
    }
}

// `lade add` lists a provider's secrets with its CLI, which can ask too:
// `op item list` asks for the account password.
#[test]
fn a_lade_add_lookup_can_ask_on_the_terminal() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempdir().unwrap();
    let project = dir.path();
    let installs = project.join("installs");
    let bin = installs.join("op/2.31.1");
    std::fs::create_dir_all(&bin).unwrap();
    let op = bin.join("op");
    std::fs::write(
        &op,
        "#!/bin/sh\nprintf 'password? ' >/dev/tty\nread -r x </dev/tty\nprintf '[{\"title\":\"%s\",\"vault\":{\"name\":\"V\"}}]' \"$x\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&op, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(
        project.join("lade.lock"),
        "[[tools.op]]\nversion = \"2.31.1\"\nbackend = \"aqua:1password/cli\"\n",
    )
    .unwrap();
    std::fs::write(project.join("lade.yml"), "").unwrap();
    let lade_bin = assert_cmd::cargo::cargo_bin("lade");
    let harness = spawn_lade(
        &lade_bin,
        project,
        &["add", "secret", "--rule", "^x", "--key", "K"],
        true,
        &[("MISE_INSTALLS_DIR", &installs)],
    );
    let (captured, _) = run_answering(
        harness,
        &[
            (b"Scheme", b"op\n"),
            (b"password? ", b"typed\n"),
            (b"Which (number)", b"\x03"),
        ],
    );
    let text = String::from_utf8_lossy(&captured);
    assert!(contains(&captured, b"V/typed"), "captured:\n{text}");
}

// Two shell secrets run at once and both ask: the terminal goes to one, then
// to the other.
#[test]
fn providers_that_ask_together_take_the_terminal_in_turn() {
    let dir = tempdir().unwrap();
    let project = dir.path();
    std::fs::write(
        project.join("lade.yml"),
        concat!(
            "\"^printf\":\n",
            "  ONE: 'sh://printf \"one? \" >/dev/tty; read -r x </dev/tty; printf %s \"$x\"'\n",
            "  TWO: 'sh://printf \"two? \" >/dev/tty; read -r x </dev/tty; printf %s \"$x\"'\n",
        ),
    )
    .unwrap();
    let lade_bin = assert_cmd::cargo::cargo_bin("lade");
    let harness = spawn_in(
        &lade_bin,
        project,
        "printf 'got %s %s\\n' ${#ONE} ${#TWO}",
        true,
    );
    let (captured, status) =
        run_answering(harness, &[(b"one? ", b"typed\n"), (b"two? ", b"typed\n")]);
    let text = String::from_utf8_lossy(&captured);
    assert!(
        status.success(),
        "lade exit status={status:?} captured:\n{text}"
    );
    assert!(contains(&captured, b"got 5 5"), "captured:\n{text}");
}

// Linux reports the end of a pty as EIO: the bytes before it are still
// masked and written.
#[test]
fn secret_as_the_last_bytes_is_masked_and_written() {
    let dir = tempdir().unwrap();
    let project = dir.path();
    write_redactor_yml(project, "SUPERSECRET");
    let lade_bin = assert_cmd::cargo::cargo_bin("lade");
    let (captured, status) = run_until_exit(&lade_bin, project, "printf 'end SUPERSECRET'", None);
    let text = String::from_utf8_lossy(&captured);
    assert!(status.success(), "lade exit status={status:?}");
    assert!(!contains(&captured, b"SUPERSECRET"), "captured:\n{text}");
    assert!(
        contains(&captured, b"end ${LADE_HARNESS_SECRET:-REDACTED}"),
        "captured:\n{text}"
    );
}

// The terminal the child reads keeps ISIG while Lade masks. Without it, Ctrl-C
// reaches the child as a byte on stdin, and a command that reads nothing never
// stops.
/// A job the shell leaves behind holds the command's terminal open: the
/// command still ends with its shell.
#[test]
fn a_masked_command_ends_with_its_shell_when_a_background_job_holds_the_terminal() {
    let dir = tempdir().unwrap();
    let project = dir.path();
    write_redactor_yml(project, "x");
    let lade_bin = assert_cmd::cargo::cargo_bin("lade");
    let harness = spawn_in(&lade_bin, project, "printf '__left__\\n'; sleep 7 &", true);
    let started = std::time::Instant::now();
    let (captured, status) = run_answering(harness, &[]);
    let text = String::from_utf8_lossy(&captured);
    assert!(contains(&captured, b"__left__"), "captured:\n{text}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(6),
        "the command outlived its shell, status={status:?} captured:\n{text}"
    );
    assert!(status.success(), "status={status:?}");
}

#[test]
fn ctrl_c_interrupts_a_masked_command() {
    let dir = tempdir().unwrap();
    let project = dir.path();
    // A one-byte secret holds no output back, so the marker shows at once.
    write_redactor_yml(project, "x");
    let lade_bin = assert_cmd::cargo::cargo_bin("lade");
    let harness = spawn_in(
        &lade_bin,
        project,
        "printf '__raw_now__\\n'; sleep 20",
        true,
    );
    let started = std::time::Instant::now();
    let (captured, status) = run_answering(harness, &[(b"__raw_now__", b"\x03")]);
    let text = String::from_utf8_lossy(&captured);
    assert!(contains(&captured, b"__raw_now__"), "captured:\n{text}");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(6),
        "Ctrl-C did not stop the command, status={status:?} captured:\n{text}"
    );
    assert!(!status.success(), "status={status:?}");
}
