//! The way into a terminal's worker: commands on a channel, and a wake for a worker that sleeps
//! on something else (the persistent PTY's socket) rather than on the channel.


use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use crate::persistent_pty::{Socket, tcp};
use crate::pty::WorkerCmd;

#[derive(Clone)]
pub(crate) struct Inbox {
    tx: Sender<WorkerCmd>,
    waker: Option<Arc<SocketWait>>,
}

impl Inbox {
    pub(crate) fn channel(tx: Sender<WorkerCmd>) -> Inbox {
        Inbox { tx, waker: None }
    }

    pub(crate) fn socket(tx: Sender<WorkerCmd>, wait: Arc<SocketWait>) -> Inbox {
        Inbox { tx, waker: Some(wait) }
    }

    pub(crate) fn send(&self, cmd: WorkerCmd) -> bool {
        let sent = self.tx.send(cmd).is_ok();
        if sent && let Some(w) = &self.waker {
            w.notify();
        }
        sent
    }

    /// Wakes the worker with nothing to do but look again (the UI read its snapshot).
    pub(crate) fn nudge(&self) {
        match &self.waker {
            Some(w) => w.notify(),
            None => {
                self.tx.send(WorkerCmd::Nudge).ok();
            }
        }
    }
}

/// A socket and the worker's wake, waited on together: the thread sleeps in the kernel until the
/// socket can be read (or written, while a frame waits to go out), a command arrives, or a
/// deadline passes. Natively it is `polling` (IOCP and AFD on Windows, epoll, kqueue); in a
/// browser, a task's wake (below).
pub(crate) struct SocketWait {
    poller: polling::Poller,
}

impl SocketWait {
    const KEY: usize = 1;
    /// One registered socket plus the poller's internal notify event: 4 slots suffice and avoid
    /// allocating a fresh `polling::Events` buffer on every `WatchedSocket::wait` call.
    const WAIT_EVENTS_CAP: NonZeroUsize = NonZeroUsize::MIN.saturating_add(3);

    pub(crate) fn new() -> std::io::Result<SocketWait> {
        Ok(SocketWait { poller: polling::Poller::new()? })
    }

    pub(crate) fn notify(&self) {
        self.poller.notify().ok();
    }

    /// Starts watching `socket` (non-blocking from here on) and returns an owning guard that
    /// deregisters it before `socket` is dropped, including when the worker unwinds.
    pub(crate) fn watch(&self, socket: Socket) -> std::io::Result<WatchedSocket<'_>> {
        let stream = tcp(&socket);
        stream.set_nonblocking(true)?;
        // SAFETY: `WatchedSocket` owns `socket`, never exposes `&mut Socket` while registered so
        // the underlying `TcpStream` cannot be swapped or closed early, and calls `poller.delete`
        // in `deregister` (invoked from both `close_blocking` and `Drop`) before Rust drops
        // `self.socket`. If `WatchedSocket` is leaked via `mem::forget`, `socket` leaks with it.
        #[allow(unsafe_code)]
        unsafe { self.poller.add(stream, polling::Event::readable(Self::KEY)) }?;
        Ok(WatchedSocket {
            reg: Registration::Registered(self),
            socket,
            events: polling::Events::with_capacity(Self::WAIT_EVENTS_CAP),
        })
    }
}

/// Explicit poller-registration state for [`WatchedSocket`].
enum Registration<'a> {
    Registered(&'a SocketWait),
    Detached,
}

/// Owns a registered persistent PTY [`Socket`] so every exit — normal return or panic unwind —
/// removes the socket from its [`SocketWait`] poller before dropping the socket handle.
pub(crate) struct WatchedSocket<'a> {
    reg: Registration<'a>,
    socket: Socket,
    events: polling::Events,
}

impl WatchedSocket<'_> {
    pub(crate) fn read(&mut self) -> tungstenite::Result<tungstenite::Message> {
        self.socket.read()
    }

    pub(crate) fn send(&mut self, message: tungstenite::Message) -> tungstenite::Result<()> {
        self.socket.send(message)
    }

    pub(crate) fn flush(&mut self) -> tungstenite::Result<()> {
        self.socket.flush()
    }

    /// Sleeps until the socket is readable (or writable, with `write`), a notify, or `timeout`.
    pub(crate) fn wait(&mut self, write: bool, timeout: Option<std::time::Duration>) {
        let Registration::Registered(wait) = self.reg else {
            return;
        };
        if wait.poller.modify(tcp(&self.socket), polling::Event::new(SocketWait::KEY, true, write)).is_err() {
            return;
        }
        self.events.clear();
        wait.poller.wait(&mut self.events, timeout).ok();
    }

    fn deregister(&mut self) {
        if let Registration::Registered(wait) = std::mem::replace(&mut self.reg, Registration::Detached) {
            wait.poller.delete(tcp(&self.socket)).ok();
        }
    }

    /// Deregisters the socket from its poller, sets short read/write timeouts, switches it back to
    /// blocking mode, and sends a clean close frame before dropping it so closing over a dead link
    /// finishes promptly instead of stalling in OS TCP retransmission.
    pub(crate) fn close_blocking(mut self) {
        const CLOSE_TIMEOUT: std::time::Duration = std::time::Duration::from_millis(250);
        self.deregister();
        let stream = tcp(&self.socket);
        stream.set_write_timeout(Some(CLOSE_TIMEOUT)).ok();
        stream.set_read_timeout(Some(CLOSE_TIMEOUT)).ok();
        stream.set_nonblocking(false).ok();
        self.socket.close(None).ok();
    }
}

impl Drop for WatchedSocket<'_> {
    fn drop(&mut self) {
        self.deregister();
    }
}

