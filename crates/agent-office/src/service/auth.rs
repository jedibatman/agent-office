//! Socket authentication: the same-user peer check and the per-start token.
//!
//! Every socket request must pass both checks or it gets 401:
//! - the peer's user id, read with `getpeereid` (`SO_PEERCRED` on Linux) when
//!   the connection is accepted, must be the service's own;
//! - the `X-Agent-Office-Token` header must match the token written to
//!   `<home>/socket-token` at this start, compared in constant time.

use std::os::fd::{AsRawFd, RawFd};
use std::sync::Arc;

use axum::extract::connect_info::Connected;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::serve::IncomingStream;
use subtle::ConstantTimeEq;
use tokio::net::UnixListener;

pub const TOKEN_HEADER: &str = "x-agent-office-token";

/// A new random token: 32 bytes as lowercase hex.
pub fn new_token() -> std::io::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| std::io::Error::other("no system randomness"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Who is on the other end of a socket connection, read once at accept.
#[derive(Debug, Clone, Copy)]
pub struct Peer {
    /// `None` when it can't be read; such a peer is never let in.
    pub uid: Option<u32>,
}

impl Connected<IncomingStream<'_, UnixListener>> for Peer {
    fn connect_info(stream: IncomingStream<'_, UnixListener>) -> Self {
        Peer {
            uid: peer_uid(stream.io().as_raw_fd()),
        }
    }
}

/// The user on the other end of `fd`, or `None` when it can't be read.
#[cfg(target_os = "macos")]
fn peer_uid(fd: RawFd) -> Option<u32> {
    let mut uid: libc::uid_t = 0;
    let mut gid: libc::gid_t = 0;
    // SAFETY: `fd` is an open socket owned by the stream for the duration of
    // this call, and both out-pointers are valid for writes.
    let rc = unsafe { libc::getpeereid(fd, &mut uid, &mut gid) };
    (rc == 0).then_some(uid)
}

/// The same on Linux, which has no `getpeereid`. Only the tests run there.
#[cfg(not(target_os = "macos"))]
fn peer_uid(fd: RawFd) -> Option<u32> {
    /// The user Linux names, as a success, for a socket that isn't connected.
    const NOBODY_CONNECTED: libc::uid_t = 4294967295;

    let size = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    let mut cred = libc::ucred {
        pid: 0,
        uid: NOBODY_CONNECTED,
        gid: 0,
    };
    let mut len = size;
    // SAFETY: `fd` is an open file owned by the caller for the duration of
    // this call, `cred` is valid for writes of `len` bytes, and `len` is valid
    // for reads and writes.
    let rc = unsafe {
        libc::getsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut cred).cast(),
            &mut len,
        )
    };
    (rc == 0 && len == size && cred.uid != NOBODY_CONNECTED).then_some(cred.uid)
}

/// The service's own user id.
pub fn own_uid() -> u32 {
    // SAFETY: geteuid has no preconditions and cannot fail.
    unsafe { libc::geteuid() }
}

/// What the checks compare against.
pub struct Auth {
    pub uid: u32,
    pub token: String,
}

impl Auth {
    fn allows(&self, peer: &Peer, header: Option<&[u8]>) -> bool {
        let same_user = peer.uid == Some(self.uid);
        let token_ok: bool = header
            .map(|h| h.ct_eq(self.token.as_bytes()).into())
            .unwrap_or(false);
        same_user && token_ok
    }
}

/// Middleware on every socket route, the fallback included.
pub async fn require_owner(
    State(auth): State<Arc<Auth>>,
    ConnectInfo(peer): ConnectInfo<Peer>,
    request: Request,
    next: Next,
) -> Response {
    let header = request.headers().get(TOKEN_HEADER).map(|v| v.as_bytes());
    if auth.allows(&peer, header) {
        next.run(request).await
    } else {
        tracing::warn!(code = "unauthorized", "socket request refused");
        unauthorized()
    }
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        axum::Json(serde_json::json!({
            "code": "unauthorized",
            "detail": "the same user and the current socket token are required",
        })),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixStream;

    use tokio::net::UnixSocket;

    use super::*;

    fn auth() -> Auth {
        Auth {
            uid: 501,
            token: "ab".repeat(32),
        }
    }

    #[test]
    fn needs_same_user_and_token() {
        let auth = auth();
        let token = auth.token.clone();
        let me = Peer { uid: Some(501) };
        assert!(auth.allows(&me, Some(token.as_bytes())));
        assert!(!auth.allows(&me, None));
        assert!(!auth.allows(&me, Some(b"ab")));
        assert!(!auth.allows(&Peer { uid: Some(502) }, Some(token.as_bytes())));
        assert!(!auth.allows(&Peer { uid: None }, Some(token.as_bytes())));
    }

    /// Whether the peer of `fd` gets in with the right token, on a service
    /// that runs as the user running the tests.
    fn lets_in(fd: &impl AsRawFd) -> bool {
        let auth = Auth {
            uid: own_uid(),
            ..auth()
        };
        let peer = Peer {
            uid: peer_uid(fd.as_raw_fd()),
        };
        auth.allows(&peer, Some(auth.token.as_bytes()))
    }

    #[test]
    fn peer_uid_reads_the_connected_user() {
        let (ours, _theirs) = UnixStream::pair().unwrap();
        assert_eq!(peer_uid(ours.as_raw_fd()), Some(own_uid()));
        assert!(lets_in(&ours));
    }

    #[test]
    fn unreadable_peer_is_refused() {
        let not_a_socket = tempfile::tempfile().unwrap();
        assert_eq!(peer_uid(not_a_socket.as_raw_fd()), None);
        assert!(!lets_in(&not_a_socket));
    }

    #[test]
    fn unconnected_peer_is_refused() {
        let unconnected = UnixSocket::new_stream().unwrap();
        assert_eq!(peer_uid(unconnected.as_raw_fd()), None);
        assert!(!lets_in(&unconnected));
    }

    #[test]
    fn tokens_are_fresh_hex() {
        let a = new_token().unwrap();
        let b = new_token().unwrap();
        assert_eq!(a.len(), 64);
        assert!(
            a.bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        assert_ne!(a, b);
    }
}
