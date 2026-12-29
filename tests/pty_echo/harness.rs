use nix::pty::{OpenptyResult, Winsize, openpty};
use nix::sys::termios::{
    ControlFlags, InputFlags, LocalFlags, OutputFlags, SetArg, SpecialCharacterIndices, Termios,
    cfsetispeed, cfsetospeed, tcsetattr,
};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub const OSC_RESPONSE: &[u8] = b"\x1b]11;rgb:1f1f/2424/2828\x1b\\";
pub const CPR_RESPONSE: &[u8] = b"\x1b[37;1R";

pub const OSC_MARKER: &[u8] = b"rgb:1f1f/2424/2828";
pub const CPR_MARKER: &[u8] = b";1R";

pub const CHILD_READY: &str = "__lade_pty_ready__";

const AGENT_SIGNALS: [&str; 13] = [
    "AGENT",
    "AI_AGENT",
    "CLAUDECODE",
    "CLAUDE_CODE",
    "CODEX_CI",
    "CODEX_SANDBOX",
    "CODEX_THREAD_ID",
    "COPILOT_MODEL",
    "CURSOR_AGENT",
    "CURSOR_EXTENSION_HOST_ROLE",
    "CURSOR_SANDBOX",
    "OPENCODE",
    "OPENCODE_PID",
];

fn cooked_termios() -> Termios {
    // Build a termios from scratch matching a typical login tty on Linux /
    // macOS: canonical input, ECHO on, sane output post-processing. Using
    // `tcgetattr` on the freshly-opened slave would also work, but the
    // exact defaults vary by libc, hardcoding is less flaky.
    let master = openpty(None, None).unwrap();
    let mut t = nix::sys::termios::tcgetattr(&master.slave).unwrap();
    drop(master);

    t.input_flags |= InputFlags::BRKINT
        | InputFlags::ICRNL
        | InputFlags::IMAXBEL
        | InputFlags::IXON
        | InputFlags::IUTF8;
    t.output_flags |= OutputFlags::OPOST | OutputFlags::ONLCR;
    t.control_flags |= ControlFlags::CS8 | ControlFlags::CREAD | ControlFlags::HUPCL;
    t.local_flags |= LocalFlags::ECHO
        | LocalFlags::ECHOE
        | LocalFlags::ECHOK
        | LocalFlags::ECHOCTL
        | LocalFlags::ICANON
        | LocalFlags::ISIG
        | LocalFlags::IEXTEN;
    t.control_chars[SpecialCharacterIndices::VEOF as usize] = 4;
    t.control_chars[SpecialCharacterIndices::VINTR as usize] = 3;
    t.control_chars[SpecialCharacterIndices::VMIN as usize] = 1;
    t.control_chars[SpecialCharacterIndices::VTIME as usize] = 0;
    cfsetispeed(&mut t, nix::sys::termios::BaudRate::B38400).unwrap();
    cfsetospeed(&mut t, nix::sys::termios::BaudRate::B38400).unwrap();
    t
}

pub struct Harness {
    pub master: File,
    pub slave: OwnedFd,
    pub child: std::process::Child,
}

pub fn spawn_with(lade_bin: &Path, project: &Path, inject_cmd: &str) -> Harness {
    spawn_in(lade_bin, project, inject_cmd, false)
}

/// `controlling`: the pty is the shell's controlling terminal, with job
/// control, as in a real one. Closing it then hangs the pty up.
pub fn spawn_in(lade_bin: &Path, project: &Path, inject_cmd: &str, controlling: bool) -> Harness {
    spawn_with_env(lade_bin, project, inject_cmd, controlling, &[])
}

/// [`spawn_in`] with extra variables for lade, for a fake provider CLI.
pub fn spawn_with_env(
    lade_bin: &Path,
    project: &Path,
    inject_cmd: &str,
    controlling: bool,
    envs: &[(&str, &Path)],
) -> Harness {
    spawn_lade(
        lade_bin,
        project,
        &["inject", inject_cmd],
        controlling,
        envs,
    )
}

/// `lade <args>` on the pty, from bash.
pub fn spawn_lade(
    lade_bin: &Path,
    project: &Path,
    args: &[&str],
    controlling: bool,
    envs: &[(&str, &Path)],
) -> Harness {
    let size = Winsize {
        ws_row: 40,
        ws_col: 120,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let OpenptyResult { master, slave } = openpty(&size, None).unwrap();
    let t = cooked_termios();
    tcsetattr(slave.as_fd(), SetArg::TCSANOW, &t).unwrap();

    let slave_in: OwnedFd = slave.try_clone().unwrap();
    let slave_out: OwnedFd = slave.try_clone().unwrap();
    let slave_err: OwnedFd = slave.try_clone().unwrap();

    // Lade runs the line in the shell that started it.
    let mut cmd = Command::new("bash");
    cmd.args(["-c", "\"$0\" \"$@\" && true"])
        .arg(lade_bin)
        .args(args)
        .current_dir(project)
        .env("HOME", project)
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .envs(envs.iter().copied())
        .stdin(Stdio::from(slave_in))
        .stdout(Stdio::from(slave_out))
        .stderr(Stdio::from(slave_err));
    // A person at this terminal: no harness the tests themselves run under.
    for key in AGENT_SIGNALS {
        cmd.env_remove(key);
    }
    // SAFETY: only async-signal-safe calls between fork and exec.
    if controlling {
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }
    let child = cmd.spawn().unwrap();

    Harness {
        master: File::from(master),
        slave,
        child,
    }
}

fn spawn(lade_bin: &Path, project: &Path) -> Harness {
    spawn_with(
        lade_bin,
        project,
        // As a program that queries the terminal: echo off on its output.
        &format!("printf '\\n'; stty -echo <&1; printf '{CHILD_READY}\\n'; sleep 0.3"),
    )
}

pub fn drive(lade_bin: &Path, project: &Path) -> Vec<u8> {
    let Harness {
        master,
        slave,
        mut child,
    } = spawn(lade_bin, project);
    drop(slave);

    let mut reader = master.try_clone().unwrap();
    let mut writer = master;

    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            if tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });

    let mut captured: Vec<u8> = Vec::new();
    let mut injected = false;
    let mut garbage_offset: Option<usize> = None;
    let deadline = Instant::now() + Duration::from_secs(10);

    while Instant::now() < deadline {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(chunk) => {
                captured.extend_from_slice(&chunk);
                if !injected && contains(&captured, CHILD_READY.as_bytes()) {
                    thread::sleep(Duration::from_millis(100));
                    garbage_offset = Some(captured.len());
                    writer
                        .write_all(OSC_RESPONSE)
                        .and_then(|_| writer.write_all(CPR_RESPONSE))
                        .and_then(|_| writer.flush())
                        .expect("inject write to master failed");
                    injected = true;
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if let Ok(Some(_)) = child.try_wait() {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if injected && let Ok(Some(_)) = child.try_wait() {
            while let Ok(chunk) = rx.recv_timeout(Duration::from_millis(50)) {
                captured.extend_from_slice(&chunk);
            }
            break;
        }
    }

    let _ = child.kill();
    assert!(
        injected,
        "harness never saw child-ready marker; captured:\n{}",
        String::from_utf8_lossy(&captured)
    );
    captured[garbage_offset.unwrap()..].to_vec()
}

pub fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

pub fn run_until_exit(
    lade_bin: &Path,
    project: &Path,
    inject_cmd: &str,
    trigger: Option<(&[u8], &[u8])>,
) -> (Vec<u8>, std::process::ExitStatus) {
    run_in(spawn_with(lade_bin, project, inject_cmd), trigger)
}

pub fn run_in(
    harness: Harness,
    trigger: Option<(&[u8], &[u8])>,
) -> (Vec<u8>, std::process::ExitStatus) {
    run_answering(harness, trigger.as_slice())
}

/// Each `(needle, response)` writes its response once, when its needle first
/// shows in the output, in whatever order the needles show.
pub fn run_answering(
    harness: Harness,
    answers: &[(&[u8], &[u8])],
) -> (Vec<u8>, std::process::ExitStatus) {
    let Harness {
        master,
        slave,
        mut child,
    } = harness;
    drop(slave);

    let mut reader = master.try_clone().unwrap();
    let mut writer = master;

    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            if tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });

    let mut captured: Vec<u8> = Vec::new();
    let mut answered = vec![false; answers.len()];
    let deadline = Instant::now() + Duration::from_secs(8);

    let status = loop {
        if let Ok(Some(s)) = child.try_wait() {
            while let Ok(chunk) = rx.recv_timeout(Duration::from_millis(50)) {
                captured.extend_from_slice(&chunk);
            }
            break s;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            break child.wait().unwrap();
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(chunk) => {
                captured.extend_from_slice(&chunk);
                for ((needle, response), done) in answers.iter().zip(answered.iter_mut()) {
                    if !*done && contains(&captured, needle) {
                        writer.write_all(response).unwrap();
                        writer.flush().unwrap();
                        *done = true;
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                break child.wait().unwrap();
            }
        }
    };

    (captured, status)
}

pub fn write_redactor_yml(project: &Path, secret_value: &str) {
    let source = project.join("source.json");
    std::fs::write(&source, format!(r#"{{"token":"{}"}}"#, secret_value)).unwrap();
    let source_url_path = source.to_str().unwrap().replace('\\', "/");
    std::fs::write(
        project.join("lade.yml"),
        format!(
            "\"^(printf|bash|read)\":\n  LADE_HARNESS_SECRET: \"file://{}?query=.token\"\n",
            source_url_path
        ),
    )
    .unwrap();
}
