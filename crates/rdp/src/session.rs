//! Opening a session and running it on its own thread.

use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use ironrdp_connector::sspi::generator::NetworkRequest;
use ironrdp_connector::sspi::network_client::NetworkClient;
use ironrdp_connector::{ClientConnector, Config, ConnectionResult};
use ironrdp_displaycontrol::client::DisplayControlClient;
use ironrdp_dvc::DrdynvcClient;
use remotething_secrets::{KnownHosts, Secret};
use tokio::sync::mpsc;

use crate::clipboard;
use crate::error::{Error, Result};
use crate::input::Input;
use crate::quality::Quality;
use crate::stats::Stats;
use crate::worker::Worker;
use crate::{settings, tls};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Short, so input and a pending frame go out while the server is quiet.
const IDLE_READ_TIMEOUT: Duration = Duration::from_millis(20);
/// How many frames or inputs may wait before the sender has to catch up.
const QUEUE: usize = 4;
const INPUT_QUEUE: usize = 256;

/// Where to connect and who to sign in as.
#[derive(Clone)]
pub struct Target {
    /// The host name or address.
    pub host: String,
    /// The TCP port, usually 3389.
    pub port: u16,
    /// The account name.
    pub username: String,
    /// Its password.
    pub password: Secret,
    /// The Windows domain, if the account is not local.
    pub domain: Option<String>,
    /// The width of the remote desktop in pixels.
    pub width: u16,
    /// The height of the remote desktop in pixels.
    pub height: u16,
    /// How to trade picture quality for bandwidth.
    pub quality: Quality,
    /// The display scaling in percent, 100 to 500; Windows scales its interface by it.
    pub scale: u32,
}

/// A full copy of the remote desktop, 4 bytes per pixel, opaque.
pub struct Frame {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Red, green, blue and alpha of every pixel, row by row.
    pub rgba: Vec<u8>,
}

/// Facts about a connection that do not change while it lasts.
#[derive(Debug, Clone)]
pub struct Info {
    /// The server's address and port as connected to.
    pub peer: SocketAddr,
    /// How the picture is sent, as far as this client asked for it.
    pub codec: &'static str,
    /// How the connection is secured.
    pub security: &'static str,
}

/// What a session tells the window.
pub enum Event {
    /// Running totals, about once per second.
    Stats(Stats),
    /// Text was copied on the server; it belongs on the local clipboard.
    Clipboard(String),
    /// A picture was copied on the server; it belongs on the local clipboard.
    ClipboardPicture(crate::dib::Picture),
    /// Files were copied, offered, moved or failed to move.
    Files(crate::files::FilesEvent),
    /// The server changed what the pointer looks like.
    Cursor(crate::cursor::Cursor),
    /// The screen changed. Only the newest frame matters.
    Frame(Frame),
    /// The session ended, with the reason when it was not the user's doing.
    Closed(Option<String>),
    /// The connection broke on the way: a reset, a timeout, or data that no
    /// longer decrypts. Connecting again usually brings the desktop back, as
    /// the server keeps the session.
    ConnectionLost(String),
}

/// Whether `error` is the network or the secure channel failing, not the server ending the session.
///
/// Windows 11 sometimes skips one TLS record while it changes the desktop size,
/// after which every later record fails to decrypt. That arrives here as invalid data.
fn connection_was_lost(error: &(dyn std::error::Error + 'static)) -> bool {
    use std::io::ErrorKind;
    error.downcast_ref::<std::io::Error>().is_some_and(|error| {
        matches!(
            error.kind(),
            ErrorKind::InvalidData
                | ErrorKind::ConnectionReset
                | ErrorKind::ConnectionAborted
                | ErrorKind::BrokenPipe
                | ErrorKind::UnexpectedEof
                | ErrorKind::TimedOut
        )
    })
}

/// A running session. It ends when this is dropped.
pub struct Session {
    /// What is known about the connection.
    pub info: Info,
    /// Frames and the end of the session, in order.
    pub events: mpsc::Receiver<Event>,
    /// Where the user's input goes.
    pub input: mpsc::Sender<Input>,
}

/// Connects, signs in and starts the session thread. This blocks until the
/// desktop is up, so call it off the UI thread.
///
/// The server's certificate must already be pinned in `known`; otherwise the
/// attempt stops before any credential is sent and the error carries it.
pub fn connect(target: Target, known: &KnownHosts) -> Result<Session> {
    let opened = open(&target, known)?;
    let info = Info {
        peer: opened.peer,
        codec: settings::CODEC,
        security: settings::SECURITY,
    };
    let (events_tx, events) = mpsc::channel(QUEUE);
    let (input, input_rx) = mpsc::channel(INPUT_QUEUE);
    std::thread::spawn(move || {
        let ended =
            Worker::new(opened.connection, opened.framed, opened.config).run(&events_tx, input_rx);
        let event = match ended {
            Ok(()) => Event::Closed(None),
            Err(error) if connection_was_lost(error.as_ref()) => {
                Event::ConnectionLost(error.to_string())
            }
            Err(error) => Event::Closed(Some(error.to_string())),
        };
        let _ = events_tx.blocking_send(event);
    });
    Ok(Session {
        info,
        events,
        input,
    })
}

pub(crate) type TlsFramed = ironrdp_blocking::Framed<tls::Stream>;

/// A signed-in connection, before the session thread takes it over.
struct Opened {
    connection: ConnectionResult,
    framed: TlsFramed,
    peer: SocketAddr,
    /// Kept to answer the server when it changes the desktop size.
    config: Config,
}

fn protocol(error: impl std::fmt::Display) -> Error {
    Error::Protocol(error.to_string())
}

fn dial(host: &str, port: u16) -> Result<TcpStream> {
    let tcp = TcpStream::connect((host, port)).map_err(|error| Error::Unreachable {
        host: host.to_string(),
        port,
        reason: error.to_string(),
    })?;
    // Input goes out at once instead of waiting for what was sent before to be confirmed.
    // Without this the connection still works, only slower.
    let _ = tcp.set_nodelay(true);
    Ok(tcp)
}

fn open(target: &Target, known: &KnownHosts) -> Result<Opened> {
    let tcp = dial(&target.host, target.port)?;
    tcp.set_read_timeout(Some(CONNECT_TIMEOUT))
        .map_err(protocol)?;
    // A second handle to the same socket, to shorten the timeout once connected.
    let socket = tcp.try_clone().map_err(protocol)?;
    let client_addr = tcp.local_addr().map_err(protocol)?;
    let peer = tcp.peer_addr().map_err(protocol)?;

    let mut framed = ironrdp_blocking::Framed::new(tcp);
    let config = settings::connector_config(target);
    let mut connector = ClientConnector::new(config.clone(), client_addr);
    // The channel the desktop is resized over.
    connector.attach_static_channel(
        DrdynvcClient::new().with_dynamic_channel(DisplayControlClient::new(|_| Ok(Vec::new()))),
    );
    // The channel text is copied over.
    connector.attach_static_channel(clipboard::channel());
    let should_upgrade =
        ironrdp_blocking::connect_begin(&mut framed, &mut connector).map_err(protocol)?;
    let tcp = framed.into_inner_no_leftover();

    let (stream, certificate, public_key) = tls::upgrade(tcp, &target.host)?;
    // Nothing secret has been sent yet; the credentials go out in CredSSP below.
    tls::check(known, &target.host, target.port, &certificate)?;

    let upgraded = ironrdp_blocking::mark_as_upgraded(should_upgrade, &mut connector);
    let mut framed = ironrdp_blocking::Framed::new(stream);
    let connection = ironrdp_blocking::connect_finalize(
        upgraded,
        connector,
        &mut framed,
        &mut NoKerberos,
        target.host.clone().into(),
        public_key,
        None,
    )
    .map_err(sign_in_error)?
    // Following a redirection to another server is not supported.
    .into_connected()
    .map_err(protocol)?;

    socket
        .set_read_timeout(Some(IDLE_READ_TIMEOUT))
        .map_err(protocol)?;
    Ok(Opened {
        connection,
        framed,
        peer,
        config,
    })
}

/// A refusal of the credentials is told apart from other failures.
fn sign_in_error(error: ironrdp_connector::ConnectorError) -> Error {
    use ironrdp_connector::ConnectorErrorKind;
    match error.kind() {
        ConnectorErrorKind::AccessDenied | ConnectorErrorKind::Credssp(_) => Error::AuthRefused,
        _ => protocol(error),
    }
}

/// CredSSP only needs the network for Kerberos. NTLM, used here, does not.
struct NoKerberos;

impl NetworkClient for NoKerberos {
    fn send(&self, _request: &NetworkRequest) -> ironrdp_connector::sspi::Result<Vec<u8>> {
        Err(ironrdp_connector::sspi::Error::new(
            ironrdp_connector::sspi::ErrorKind::NoAuthenticatingAuthority,
            "Kerberos is not supported",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error as IoError, ErrorKind};

    #[test]
    fn input_is_not_held_back() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        assert!(dial("127.0.0.1", port).unwrap().nodelay().unwrap());
    }

    #[test]
    fn data_that_no_longer_decrypts_counts_as_a_lost_connection() {
        let error = IoError::new(ErrorKind::InvalidData, "cannot decrypt peer's message");

        assert!(connection_was_lost(&error));
    }

    #[test]
    fn a_reset_and_a_cut_connection_count_as_lost() {
        assert!(connection_was_lost(&IoError::from(
            ErrorKind::ConnectionReset
        )));
        assert!(connection_was_lost(&IoError::from(
            ErrorKind::UnexpectedEof
        )));
    }

    #[test]
    fn other_errors_do_not() {
        assert!(!connection_was_lost(&IoError::from(
            ErrorKind::PermissionDenied
        )));
        let not_io = std::fmt::Error;
        assert!(!connection_was_lost(&not_io));
    }
}
