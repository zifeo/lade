//! What outlives Lade must hold no fd of the line that started it: the end
//! of a pipe it kept would leave the reader waiting.
//!
//! macOS also creates a socket, then marks it close-on-exec: a child forked
//! by another thread in between keeps it across `exec`. A provider that kept
//! another tunnel's listener would hold that port after the tunnel stopped.

use std::io;
#[cfg(target_os = "macos")]
use std::mem::size_of;

/// Every fd of this process above stdio closes in what it starts from now on.
pub(crate) fn close_fds_on_exec() -> io::Result<()> {
    OpenFds::new().close_on_exec()
}

#[cfg(target_os = "macos")]
const FD_INFO: usize = size_of::<libc::proc_fdinfo>();
/// Room for the fds other threads open between `new` and the fork.
#[cfg(target_os = "macos")]
const HEADROOM: usize = 256;

#[cfg(target_os = "macos")]
pub(super) struct OpenFds(Vec<libc::proc_fdinfo>);

#[cfg(target_os = "macos")]
impl OpenFds {
    /// Allocates in the parent: the forked child may not.
    pub(super) fn new() -> Self {
        let bytes = unsafe { list(libc::getpid(), std::ptr::null_mut(), 0) };
        let count = usize::try_from(bytes).unwrap_or(0) / FD_INFO;
        Self(Vec::with_capacity(count + HEADROOM))
    }

    /// In the forked child: every fd above stdio closes on `exec`.
    pub(super) fn close_on_exec(&mut self) -> io::Result<()> {
        let capacity = self.0.capacity();
        let size = i32::try_from(capacity * FD_INFO).map_err(io::Error::other)?;
        let bytes = unsafe { list(libc::getpid(), self.0.as_mut_ptr().cast(), size) };
        // 0 is a refusal, as under a sandbox: stdio alone gives more.
        if bytes <= 0 {
            return Err(io::Error::last_os_error());
        }
        let count = usize::try_from(bytes).map_err(io::Error::other)? / FD_INFO;
        if count == capacity {
            return Err(io::Error::other("open fds overflow the list"));
        }
        unsafe { self.0.set_len(count) };
        // § one ewd09vh5j.d@0yh5f
        for info in &self.0 {
            if info.proc_fd > 2 {
                unsafe { libc::fcntl(info.proc_fd, libc::F_SETFD, libc::FD_CLOEXEC) };
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
unsafe fn list(pid: i32, buffer: *mut libc::c_void, size: i32) -> i32 {
    unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, buffer, size) }
}

/// An fd another thread opens after `new` is close-on-exec from the start.
#[cfg(not(target_os = "macos"))]
pub(super) struct OpenFds(io::Result<Vec<libc::c_int>>);

#[cfg(not(target_os = "macos"))]
impl OpenFds {
    /// Lists in the parent: the forked child may not allocate.
    pub(super) fn new() -> Self {
        Self(std::fs::read_dir("/proc/self/fd").and_then(|entries| {
            entries
                .map(|entry| {
                    let name = entry?.file_name();
                    name.to_str()
                        .and_then(|name| name.parse().ok())
                        .ok_or_else(|| io::Error::from_raw_os_error(libc::EINVAL))
                })
                .collect()
        }))
    }

    /// In the forked child: every fd above stdio closes on `exec`.
    pub(super) fn close_on_exec(&mut self) -> io::Result<()> {
        let fds = match &self.0 {
            Ok(fds) => fds,
            Err(error) => {
                let errno = error.raw_os_error().unwrap_or(libc::EIO);
                return Err(io::Error::from_raw_os_error(errno));
            }
        };
        for fd in fds.iter().filter(|fd| **fd > 2) {
            // The fd of the listing itself is closed by now.
            unsafe { libc::fcntl(*fd, libc::F_SETFD, libc::FD_CLOEXEC) };
        }
        Ok(())
    }
}
