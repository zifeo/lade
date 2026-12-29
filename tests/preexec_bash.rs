#![cfg(unix)]

//! The pre-exec hook in an interactive bash on a terminal. There, bash opens
//! a line's pipes before it runs the hook, so what `lade set` starts inherits
//! them.

mod common;

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const LOAD: &str = "eval \"$(lade on)\"\n";

/// The bash on `PATH`, and macOS's own 3.2 when that is another one.
fn each_bash(check: impl Fn(&str)) {
    check("bash");
    if cfg!(target_os = "macos") {
        check("/bin/bash");
    }
}

/// Types `lines` in a `bash` whose profile is `profile`, and gives what the
/// terminal showed. Fails when the shell does not get through them.
fn type_in(bash: &str, yml: &str, profile: &str, lines: &str) -> String {
    let home = &tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    std::fs::write(project.path().join("lade.yml"), yml).unwrap();
    let rc = home.path().join(".bashrc");
    std::fs::write(&rc, profile).unwrap();
    // A debug build writes `cargo run --` in its hook.
    common::fake_cli(home, "cargo", "shift 2\nexec lade \"$@\"");
    let lade_dir = Path::new(env!("CARGO_BIN_EXE_lade")).parent().unwrap();
    let path = std::env::join_paths(
        [home.path().to_path_buf(), lade_dir.to_path_buf()]
            .into_iter()
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();

    let pty = nix::pty::openpty(None, None).unwrap();
    let mut shell = common::with_lade_env(Command::new(bash), home.path());
    shell
        .arg("--rcfile")
        .arg(&rc)
        .arg("-i")
        .current_dir(project.path())
        .env("PATH", path)
        .env("TERM", "dumb")
        .env_remove("PROMPT_COMMAND")
        .stdin(Stdio::from(pty.slave.try_clone().unwrap()))
        .stdout(Stdio::from(pty.slave.try_clone().unwrap()))
        .stderr(Stdio::from(pty.slave));
    // SAFETY: only async-signal-safe calls between fork and exec.
    unsafe {
        shell.pre_exec(|| {
            if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = shell.spawn().unwrap();
    drop(shell);

    let shown = read_in_background(pty.master.try_clone().unwrap());
    let mut keyboard = File::from(pty.master);
    keyboard.write_all(lines.as_bytes()).unwrap();
    keyboard.write_all(b"exit\n").unwrap();

    let deadline = Instant::now() + Duration::from_secs(20);
    let mut text = Vec::new();
    let ended = loop {
        while let Ok(chunk) = shown.recv_timeout(Duration::from_millis(50)) {
            text.extend(chunk);
        }
        if child.try_wait().unwrap().is_some() {
            break true;
        }
        if Instant::now() > deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            break false;
        }
    };
    while let Ok(chunk) = shown.recv_timeout(Duration::from_millis(200)) {
        text.extend(chunk);
    }
    common::lade(home.path())
        .current_dir(project.path())
        .args(["log", "prune", "--hub"])
        .assert()
        .success();
    let text = String::from_utf8_lossy(&text).into_owned();
    assert!(ended, "{bash} never got through its lines:\n{text}");
    text
}

fn read_in_background(master: OwnedFd) -> mpsc::Receiver<Vec<u8>> {
    let mut master = File::from(master);
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n) = master.read(&mut buf) {
            if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    rx
}

const HELLO: &str = "\"^printenv\":\n  GREETING: hello\n";
const PIPED: &str = "printenv GREETING | tr a-z A-Z\necho \"back $((40 + 2))\"\n";
const LEFT: &str = "echo \"left ${GREETING-nothing}\"\n";

/// The hub outlives the line: one that held its pipe would keep `tr` waiting.
#[test]
fn a_piped_line_that_starts_the_hub_gives_the_prompt_back() {
    each_bash(|bash| {
        let yml = "\"^printenv\":\n  \".\":\n    ttl: 5m\n  GREETING: \"sh://echo hello\"\n";
        let shown = type_in(bash, yml, LOAD, PIPED);
        assert!(shown.contains("HELLO"), "{bash}: {shown}");
        assert!(shown.contains("back 42"), "{bash}: {shown}");
    });
}

/// A provider CLI may leave a daemon behind.
#[test]
fn a_piped_line_does_not_wait_for_what_its_provider_left_behind() {
    let yml = "\"^printenv\":\n  GREETING: \"sh://(sleep 25 >/dev/null 2>&1 &); echo hello\"\n";
    let shown = type_in("bash", yml, LOAD, PIPED);
    assert!(shown.contains("HELLO"), "{shown}");
    assert!(shown.contains("back 42"), "{shown}");
}

/// Two lines in a profile, or a reload after an upgrade.
#[test]
fn a_second_load_keeps_the_hook_and_the_rest_of_the_profile() {
    each_bash(|bash| {
        let shown = type_in(
            bash,
            HELLO,
            &format!("{LOAD}{LOAD}echo \"profile $((40 + 1))\"\n"),
            &format!(
                "printenv GREETING | tr a-z A-Z\n{LOAD}printenv GREETING | tr a-z B-ZA\n\
                 {LEFT}echo ${{preexec_functions[*]}}\n"
            ),
        );
        assert!(shown.contains("profile 41"), "{bash}: {shown}");
        assert!(shown.contains("HELLO"), "{bash}: {shown}");
        assert!(shown.contains("IFMMP"), "{bash}: {shown}");
        assert!(shown.contains("left nothing"), "{bash}: {shown}");
        assert_eq!(shown.matches("preexec_lade").count(), 1, "{bash}: {shown}");
    });
}

/// Setting `PROMPT_COMMAND` drops the after-hook that restores the shell.
#[test]
fn a_prompt_command_set_again_leaves_no_secret_in_the_shell() {
    each_bash(|bash| {
        let prompt = "PROMPT_COMMAND='PROMPTED=$((${PROMPTED-0} + 1))'\n";
        for (profile, again) in [
            (
                format!("{prompt}{LOAD}"),
                "source ~/.bashrc\nsource ~/.bashrc\n",
            ),
            (LOAD.to_string(), prompt),
        ] {
            let shown = type_in(
                bash,
                HELLO,
                &profile,
                &format!("{again}{PIPED}{LEFT}echo \"prompted ${{PROMPTED:+yes}}\"\n"),
            );
            assert!(shown.contains("left nothing"), "{bash}: {shown}");
            assert!(shown.contains("prompted yes"), "{bash}: {shown}");
            // Without an array `PROMPT_COMMAND`, bash-preexec stops there.
            if bash == "bash" && has_array_prompt_command() {
                assert!(shown.contains("HELLO"), "{bash}: {shown}");
            }
        }
    });
}

/// bash 5.1 and later.
fn has_array_prompt_command() -> bool {
    Command::new("bash")
        .args(["-c", "((BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] >= 501))"])
        .status()
        .unwrap()
        .success()
}

/// bash-preexec before 0.5.0 marks itself loaded by `__bp_imported` alone.
#[test]
fn another_tools_older_bash_preexec_runs_the_hook() {
    each_bash(|bash| {
        let other = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/bash-preexec.sh");
        let shown = type_in(
            bash,
            HELLO,
            &format!("source '{other}'\nunset bash_preexec_imported\n{LOAD}"),
            &format!("{PIPED}{LEFT}"),
        );
        assert!(shown.contains("HELLO"), "{bash}: {shown}");
        assert!(shown.contains("left nothing"), "{bash}: {shown}");
    });
}

/// bash 5.3 runs the hook from `PS0`, older ones from the DEBUG trap: a
/// refused line must not run in either.
#[test]
fn a_refused_line_does_not_run() {
    each_bash(|bash| {
        let shown = type_in(
            bash,
            "\"touch.*\": [unclosed\n",
            LOAD,
            "touch ~/ran\n[ -e ~/ran ] || echo \"kept $((40 + 2))\"\n",
        );
        assert!(shown.contains("kept 42"), "{bash}: {shown}");
    });
}
