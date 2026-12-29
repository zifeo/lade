#![cfg(unix)]

use crate::preexec::Shell;
use crate::redact::Redactor;
use anyhow::Result;
use nix::sys::{
    signal::{SigSet, Signal},
    termios::{LocalFlags, SetArg, SpecialCharacterIndices, Termios, tcgetattr, tcsetattr},
};
use std::{
    fs::File,
    os::fd::{AsFd, AsRawFd, OwnedFd},
    path::Path,
    process::Stdio,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
};

#[cfg(unix)]
pub fn run(
    shell: &Shell,
    command: &str,
    env: std::collections::HashMap<String, String>,
    cwd: &Path,
    redactor: Arc<Redactor>,
    after_spawn: impl FnOnce(),
) -> Result<i32> {
    use nix::pty::{OpenptyResult, openpty};

    let size = pty_winsize();
    let stdin_modes = StdinModes::save()?;
    // The child reads the user's terminal and writes to this one. Both start
    // with the same modes, so a prompt reads a line as without masking.
    // § one fe8gp3s51.c@64pkd
    let OpenptyResult { master, slave } = openpty(&size, Some(&stdin_modes.original))?;
    let modes = tcgetattr(&master)?;

    let watch = crate::child_signals::ChildWatch::new();
    let spawned = super::spawn_child(shell, command, env, cwd, |cmd| {
        let slave_out: OwnedFd = slave.try_clone()?;
        let slave_err: OwnedFd = slave.try_clone()?;
        cmd.stdin(Stdio::inherit())
            .stdout(Stdio::from(slave_out))
            .stderr(Stdio::from(slave_err));
        Ok(())
    });
    // § mzce8bpjn.a@4xrq6
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => {
            after_spawn();
            return Err(error.into());
        }
    };
    watch.set_pid(child.id(), false);

    drop(slave);

    let _resize = setup_sigwinch_resize(&master);

    // Cloning the master fd decouples the redactor read loop from the
    // resize thread's own clone of `master`.
    let master_for_read = master.try_clone()?;
    let child_done = Arc::new(AtomicBool::new(false));
    let mut master_reader = MasterReader {
        file: File::from(master_for_read),
        child_done: Arc::clone(&child_done),
        start: modes.clone(),
        modes,
        before: None,
    };
    // The pump starts before the diary write, so a slow diary never holds
    // the output back.
    let pump = std::thread::spawn(move || {
        // An interactive shell as the child takes the foreground: setting the
        // terminal's modes from behind it would stop Lade.
        let _ = SigSet::from(Signal::SIGTTOU).thread_block();
        let _ = redactor.stream(&mut master_reader, &mut std::io::stdout().lock());
    });
    after_spawn();
    let status = child.wait();
    child_done.store(true, Ordering::Release);
    let _ = pump.join();
    let status = status?;
    // § end mzce8bpjn.a
    watch.clear_pid();
    drop(_resize);
    drop(master);
    // § one tk1e8j9nf.b@qvcbd
    Ok(super::exit_code(status))
}

/// Linux answers `EIO`, not end of file, on a master whose child side has
/// closed. As an error it would drop the redactor's carry, the last bytes
/// the command wrote.
///
/// Once the child is gone, a quiet master is the end too: a grandchild the
/// shell left behind, a `sleep` bash 3.2 starts after its SIGINT, holds the
/// child side open and would keep Lade waiting on it.
struct MasterReader {
    file: File,
    child_done: Arc<AtomicBool>,
    /// The child side's modes, as they started and as last seen.
    start: Termios,
    modes: Termios,
    /// The modes of the user's terminal before Lade copied others there.
    before: Option<Termios>,
}

impl MasterReader {
    /// A program that sets its output terminal's modes, a full-screen one or
    /// one that turns echo off to query the terminal, means the terminal it
    /// reads too: that one is the user's.
    fn follow_modes(&mut self) {
        let Ok(modes) = tcgetattr(&self.file) else {
            return;
        };
        if same_modes(&modes, &self.modes) {
            return;
        }
        let last = std::mem::replace(&mut self.modes, modes);
        let Ok(current) = tcgetattr(std::io::stdin()) else {
            return;
        };
        // § fe8gp3s51.c@yhmkb
        if !same_modes(&self.modes, &self.start) {
            self.before.get_or_insert(current);
            let _ = tcsetattr(std::io::stdin(), SetArg::TCSANOW, &self.modes);
        } else if let Some(before) = self.before.take()
            // Else the command set the user's terminal itself since.
            && same_modes(&current, &last)
        {
            // Not the start modes: an earlier `stty -echo` still hides input.
            let _ = tcsetattr(std::io::stdin(), SetArg::TCSANOW, &before);
        }
        // § end fe8gp3s51.c
    }
}

/// `Termios` equality also reads bytes musl's `tcgetattr` leaves unset, and
/// PENDIN, which macOS sets by itself.
fn same_modes(a: &Termios, b: &Termios) -> bool {
    let key = |t: &Termios| {
        (
            t.input_flags,
            t.output_flags,
            t.control_flags,
            t.local_flags - LocalFlags::PENDIN,
            t.control_chars[SpecialCharacterIndices::VMIN as usize],
            t.control_chars[SpecialCharacterIndices::VTIME as usize],
        )
    };
    key(a) == key(b)
}

/// How long a master stays quiet, once the child is gone, before it ends.
const QUIET_AFTER_CHILD_MS: u16 = 50;
/// How often a read waiting on a quiet master looks whether the child is
/// gone or changed its terminal's modes. A master whose child side closes
/// wakes it at once.
const CHILD_CHECK_MS: u16 = 200;

impl std::io::Read for MasterReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        // § bjcpdnsd2.d@h21yq
        loop {
            let done = self.child_done.load(Ordering::Acquire);
            let timeout = nix::poll::PollTimeout::from(if done {
                QUIET_AFTER_CHILD_MS
            } else {
                CHILD_CHECK_MS
            });
            let mut fds = [nix::poll::PollFd::new(
                self.file.as_fd(),
                nix::poll::PollFlags::POLLIN,
            )];
            match nix::poll::poll(&mut fds, timeout) {
                Ok(0) if done => return Ok(0),
                Ok(0) | Err(nix::errno::Errno::EINTR) => {
                    self.follow_modes();
                    continue;
                }
                Ok(_) => {}
                Err(error) => return Err(error.into()),
            }
            let read = self.file.read(buf);
            // Before the output is written: a query's reply must not echo.
            self.follow_modes();
            return match read {
                Err(error) if error.raw_os_error() == Some(nix::libc::EIO) => Ok(0),
                read => read,
            };
        }
    }
}

#[cfg(unix)]
fn pty_winsize() -> nix::pty::Winsize {
    let mut ws: nix::libc::winsize = unsafe { std::mem::zeroed() };
    if unsafe { nix::libc::ioctl(nix::libc::STDOUT_FILENO, nix::libc::TIOCGWINSZ, &mut ws) } == 0
        && ws.ws_row > 0
        && ws.ws_col > 0
    {
        return nix::pty::Winsize {
            ws_row: ws.ws_row,
            ws_col: ws.ws_col,
            ws_xpixel: ws.ws_xpixel,
            ws_ypixel: ws.ws_ypixel,
        };
    }
    nix::pty::Winsize {
        ws_row: 24,
        ws_col: 80,
        ws_xpixel: 0,
        ws_ypixel: 0,
    }
}

#[cfg(unix)]
fn setup_sigwinch_resize(master: &OwnedFd) -> ResizeWatch {
    use nix::sys::signal::SigHandler;

    static SIGWINCH_PENDING: AtomicBool = AtomicBool::new(false);

    extern "C" fn handler(_: nix::libc::c_int) {
        SIGWINCH_PENDING.store(true, Ordering::Relaxed);
    }
    unsafe { nix::sys::signal::signal(Signal::SIGWINCH, SigHandler::Handler(handler)).ok() };

    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();
    let thread = master.try_clone().ok().map(|fd| {
        std::thread::spawn(move || {
            while !stop_thread.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(50));
                if SIGWINCH_PENDING.swap(false, Ordering::Relaxed) {
                    let mut ws: nix::libc::winsize = unsafe { std::mem::zeroed() };
                    if unsafe {
                        nix::libc::ioctl(nix::libc::STDOUT_FILENO, nix::libc::TIOCGWINSZ, &mut ws)
                    } == 0
                    {
                        unsafe { nix::libc::ioctl(fd.as_raw_fd(), nix::libc::TIOCSWINSZ, &ws) };
                    }
                }
            }
        })
    });
    ResizeWatch { stop, thread }
}

#[cfg(unix)]
struct ResizeWatch {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

#[cfg(unix)]
impl Drop for ResizeWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The modes of the user's terminal, set back once the command ends.
struct StdinModes {
    original: Termios,
}

impl StdinModes {
    fn save() -> Result<Self> {
        Ok(Self {
            original: tcgetattr(std::io::stdin())?,
        })
    }
}

impl Drop for StdinModes {
    fn drop(&mut self) {
        let _ = tcsetattr(std::io::stdin(), SetArg::TCSANOW, &self.original);
    }
}
