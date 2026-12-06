//! macOS creates a socket, then marks it close-on-exec: a child forked by
//! another thread in between keeps it across `exec`. A provider that kept
//! another tunnel's listener would hold that port after the tunnel stopped.

use std::io;
use std::mem::size_of;

const FD_INFO: usize = size_of::<libc::proc_fdinfo>();
/// Room for the fds other threads open between `new` and the fork.
const HEADROOM: usize = 256;

pub(super) struct OpenFds(Vec<libc::proc_fdinfo>);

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
        let count = usize::try_from(bytes).map_err(|_| io::Error::last_os_error())? / FD_INFO;
        if count == capacity {
            return Err(io::Error::other("open fds overflow the list"));
        }
        unsafe { self.0.set_len(count) };
        // § one ewd09vh5j.d@436vb
        for info in &self.0 {
            if info.proc_fd > 2 {
                unsafe { libc::fcntl(info.proc_fd, libc::F_SETFD, libc::FD_CLOEXEC) };
            }
        }
        Ok(())
    }
}

unsafe fn list(pid: i32, buffer: *mut libc::c_void, size: i32) -> i32 {
    unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, buffer, size) }
}
