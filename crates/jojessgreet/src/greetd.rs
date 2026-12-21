//! The greetd conversation, on its own thread.
//!
//! The UI sends [`ToGreetd`] and receives [`FromGreetd`] over channels, so a
//! slow PAM (a wrong password can take seconds) never freezes the animations.
//! Only this thread touches the socket.
//!
//! Secrets: the UI hands over answers in [`Zeroizing`] strings. The framed
//! JSON (which contains the answer) is serialized into a buffer we wipe after
//! writing, and the request's own copy is wiped too. We use greetd_ipc's
//! types but frame messages ourselves (4-byte native-endian length + JSON),
//! because its codec doesn't wipe its buffers.

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use greetd_ipc::{AuthMessageType, ErrorType, Request, Response};
use zeroize::{Zeroize, Zeroizing};

/// UI -> greetd thread.
pub enum ToGreetd {
    /// Start a login for this user.
    Login(String),
    /// Answer the current prompt.
    Answer(Zeroizing<String>),
    /// Logged in: start the session.
    Start { cmd: Vec<String>, env: Vec<String> },
    /// Abandon the current login.
    Cancel,
}

/// greetd thread -> UI.
#[derive(Debug, PartialEq, Eq)]
pub enum FromGreetd {
    /// A question to answer; `secret` means don't echo it.
    Prompt {
        text: String,
        secret: bool,
    },
    /// Informational or error text from PAM, already acknowledged.
    Info(String),
    PamError(String),
    /// Wrong answer; the login was cancelled.
    AuthFailed(String),
    /// Authentication done: send `Start`.
    LoggedIn,
    /// The session will start once the greeter exits.
    Started,
    /// Something else went wrong; the login was cancelled.
    Failed(String),
}

/// How requests reach greetd: the real socket, or a fake for testing.
pub trait Transport: Send {
    fn call(&mut self, req: &Request) -> io::Result<Response>;
}

pub struct Socket(UnixStream);

impl Socket {
    /// Connects to `$GREETD_SOCK`.
    pub fn connect() -> io::Result<Self> {
        let path = std::env::var_os("GREETD_SOCK")
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "GREETD_SOCK is not set"))?;
        Ok(Socket(UnixStream::connect(path)?))
    }
}

impl Transport for Socket {
    fn call(&mut self, req: &Request) -> io::Result<Response> {
        let mut body = Zeroizing::new(serde_json::to_vec(req).map_err(io::Error::other)?);
        let len = u32::try_from(body.len()).map_err(io::Error::other)?;
        let mut frame = Zeroizing::new(Vec::with_capacity(4 + body.len()));
        frame.extend_from_slice(&len.to_ne_bytes());
        frame.extend_from_slice(&body);
        body.zeroize();
        self.0.write_all(&frame)?;

        let mut len = [0u8; 4];
        self.0.read_exact(&mut len)?;
        let len = u32::from_ne_bytes(len) as usize;
        if len > 1 << 20 {
            return Err(io::Error::other("greetd reply too large"));
        }
        let mut reply = vec![0u8; len];
        self.0.read_exact(&mut reply)?;
        serde_json::from_slice(&reply).map_err(io::Error::other)
    }
}

/// A pretend greetd for `--mock`: any user, password `mock`. Answering `info`
/// first shows an info message, to exercise multi-step logins.
#[derive(Default)]
pub struct Mock {
    user: Option<String>,
    stage: u8,
}

impl Transport for Mock {
    fn call(&mut self, req: &Request) -> io::Result<Response> {
        let secret = |msg: &str| Response::AuthMessage {
            auth_message_type: AuthMessageType::Secret,
            auth_message: msg.into(),
        };
        Ok(match req {
            Request::CreateSession { username } => {
                self.user = Some(username.clone());
                self.stage = 0;
                secret("Password:")
            }
            Request::PostAuthMessageResponse { response } => {
                match (self.stage, response.as_deref()) {
                    (1, _) => {
                        self.stage = 0;
                        secret("Password (for real this time):")
                    }
                    (_, Some("mock")) => Response::Success,
                    (_, Some("info")) => {
                        self.stage = 1;
                        Response::AuthMessage {
                            auth_message_type: AuthMessageType::Info,
                            auth_message: "mock: here's an info message".into(),
                        }
                    }
                    _ => {
                        thread::sleep(Duration::from_millis(800));
                        Response::Error {
                            error_type: ErrorType::AuthError,
                            description: "mock: wrong password (it's 'mock')".into(),
                        }
                    }
                }
            }
            Request::StartSession { .. } => Response::Success,
            Request::CancelSession => {
                self.user = None;
                Response::Success
            }
        })
    }
}

/// Starts the greetd thread.
pub fn spawn(transport: Box<dyn Transport>) -> (Sender<ToGreetd>, Receiver<FromGreetd>) {
    let (to_tx, to_rx) = channel();
    let (from_tx, from_rx) = channel();
    thread::Builder::new()
        .name("greetd".into())
        .spawn(move || run(transport, to_rx, from_tx))
        .expect("spawn greetd thread");
    (to_tx, from_rx)
}

fn run(mut t: Box<dyn Transport>, rx: Receiver<ToGreetd>, tx: Sender<FromGreetd>) {
    while let Ok(msg) = rx.recv() {
        let out = handle(t.as_mut(), msg);
        for m in out {
            if tx.send(m).is_err() {
                return;
            }
        }
    }
}

/// One UI message in, the replies for the UI out.
pub fn handle(t: &mut dyn Transport, msg: ToGreetd) -> Vec<FromGreetd> {
    let req = match msg {
        ToGreetd::Login(username) => Request::CreateSession { username },
        ToGreetd::Answer(answer) => Request::PostAuthMessageResponse {
            response: Some(String::from(answer.as_str())),
        },
        ToGreetd::Start { cmd, env } => {
            return match t.call(&Request::StartSession { cmd, env }) {
                Ok(Response::Success) => vec![FromGreetd::Started],
                Ok(Response::Error { description, .. }) => {
                    let _ = t.call(&Request::CancelSession);
                    vec![FromGreetd::Failed(description)]
                }
                Ok(other) => {
                    let _ = t.call(&Request::CancelSession);
                    vec![FromGreetd::Failed(format!("unexpected reply: {other:?}"))]
                }
                Err(e) => vec![FromGreetd::Failed(format!("greetd: {e}"))],
            };
        }
        ToGreetd::Cancel => {
            let _ = t.call(&Request::CancelSession);
            return vec![];
        }
    };
    conversation(t, req)
}

/// Sends `req`, then keeps acknowledging info/error messages until greetd
/// asks a question, succeeds, or fails.
fn conversation(t: &mut dyn Transport, mut req: Request) -> Vec<FromGreetd> {
    let mut out = Vec::new();
    loop {
        let reply = t.call(&req);
        wipe(&mut req);
        match reply {
            Ok(Response::Success) => {
                out.push(FromGreetd::LoggedIn);
                return out;
            }
            Ok(Response::AuthMessage {
                auth_message_type,
                auth_message,
            }) => {
                let (secret, note) = match auth_message_type {
                    AuthMessageType::Visible => (false, None),
                    AuthMessageType::Secret => (true, None),
                    AuthMessageType::Info => (false, Some(FromGreetd::Info(auth_message.clone()))),
                    AuthMessageType::Error => {
                        (false, Some(FromGreetd::PamError(auth_message.clone())))
                    }
                };
                match note {
                    // Info/error: show it, acknowledge it, keep going.
                    Some(n) => {
                        out.push(n);
                        req = Request::PostAuthMessageResponse { response: None };
                    }
                    None => {
                        out.push(FromGreetd::Prompt {
                            text: auth_message,
                            secret,
                        });
                        return out;
                    }
                }
            }
            Ok(Response::Error {
                error_type,
                description,
            }) => {
                let _ = t.call(&Request::CancelSession);
                out.push(match error_type {
                    ErrorType::AuthError => FromGreetd::AuthFailed(description),
                    ErrorType::Error => FromGreetd::Failed(description),
                });
                return out;
            }
            Err(e) => {
                out.push(FromGreetd::Failed(format!("greetd: {e}")));
                return out;
            }
        }
    }
}

fn wipe(req: &mut Request) {
    if let Request::PostAuthMessageResponse { response: Some(s) } = req {
        s.zeroize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(s: &str) -> ToGreetd {
        ToGreetd::Answer(Zeroizing::new(s.into()))
    }

    #[test]
    fn mock_happy_path() {
        let mut m = Mock::default();
        assert_eq!(
            handle(&mut m, ToGreetd::Login("jojess".into())),
            [FromGreetd::Prompt {
                text: "Password:".into(),
                secret: true
            }]
        );
        assert_eq!(handle(&mut m, answer("mock")), [FromGreetd::LoggedIn]);
        assert_eq!(
            handle(
                &mut m,
                ToGreetd::Start {
                    cmd: vec!["i3".into()],
                    env: vec![]
                }
            ),
            [FromGreetd::Started]
        );
    }

    #[test]
    fn info_messages_are_acknowledged_automatically() {
        let mut m = Mock::default();
        handle(&mut m, ToGreetd::Login("jojess".into()));
        assert_eq!(
            handle(&mut m, answer("info")),
            [
                FromGreetd::Info("mock: here's an info message".into()),
                FromGreetd::Prompt {
                    text: "Password (for real this time):".into(),
                    secret: true
                },
            ]
        );
        assert_eq!(handle(&mut m, answer("mock")), [FromGreetd::LoggedIn]);
    }

    #[test]
    fn wrong_password_fails_and_cancels() {
        let mut m = Mock::default();
        handle(&mut m, ToGreetd::Login("jojess".into()));
        let out = handle(&mut m, answer("nope"));
        assert!(matches!(out.as_slice(), [FromGreetd::AuthFailed(_)]));
        assert_eq!(m.user, None, "session was cancelled");
    }

    #[test]
    fn socket_framing_round_trips() {
        let (a, mut b) = UnixStream::pair().unwrap();
        let server = thread::spawn(move || {
            let mut len = [0u8; 4];
            b.read_exact(&mut len).unwrap();
            let mut body = vec![0u8; u32::from_ne_bytes(len) as usize];
            b.read_exact(&mut body).unwrap();
            let req: Request = serde_json::from_slice(&body).unwrap();
            assert!(matches!(req, Request::CreateSession { ref username } if username == "jojess"));
            let reply = serde_json::to_vec(&Response::Success).unwrap();
            b.write_all(&(reply.len() as u32).to_ne_bytes()).unwrap();
            b.write_all(&reply).unwrap();
        });
        let mut s = Socket(a);
        assert_eq!(
            handle(&mut s, ToGreetd::Login("jojess".into())),
            [FromGreetd::LoggedIn]
        );
        server.join().unwrap();
    }
}
