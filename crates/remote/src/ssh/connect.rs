//! Connecting and signing in.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use remotething_secrets::{KnownHosts, Secret};
use russh::client::{self, KeyboardInteractiveAuthResponse};
use russh::keys::PrivateKeyWithHashAlg;
use russh::keys::agent::client::AgentClient;
use tokio::net::TcpStream;
use tokio::sync::{mpsc, oneshot};

use super::host_certificate;
use super::host_key::{Handler, Learned, Refusal};
use super::{
    Auth, Challenge, Connection, Endpoint, Error, Hop, Prompt, Result, Shell, TerminalSize, shell,
};

/// For reaching the server, the handshake and the sign-in together.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
/// Keeps firewalls from dropping an idle session.
const KEEPALIVE: Duration = Duration::from_secs(30);
/// What the remote programs are told the terminal is.
const TERMINAL_TYPE: &str = "xterm-256color";
/// What a jump host is told the relayed connection comes from.
const LOCAL_ORIGIN: &str = "127.0.0.1";

/// Connects to `endpoint`, signs in and starts a shell in a terminal of `size`.
///
/// The server's key must already be in `known`; otherwise the attempt stops
/// before any credential is sent and the error carries the key to show.
pub async fn open_shell(
    endpoint: &Endpoint,
    auth: &Auth,
    known: KnownHosts,
    size: TerminalSize,
) -> Result<Shell> {
    open_shell_through(&[], endpoint, auth, known, size).await
}

/// Like [`open_shell`], reaching the target through `jumps` in order: the
/// first is connected to directly, each next one from the one before it.
///
/// Every server on the way has its key checked against `known` and is signed
/// in to with its own credentials. The connections to the jump hosts stay
/// open for as long as the shell's connection does.
pub async fn open_shell_through(
    jumps: &[Hop],
    endpoint: &Endpoint,
    auth: &Auth,
    known: KnownHosts,
    size: TerminalSize,
) -> Result<Shell> {
    open_shell_running(jumps, endpoint, auth, known, size, None).await
}

/// Like [`open_shell_through`], but runs `command` in the terminal instead of the login
/// shell when there is one. The session ends when the command does.
pub async fn open_shell_running(
    jumps: &[Hop],
    endpoint: &Endpoint,
    auth: &Auth,
    known: KnownHosts,
    size: TerminalSize,
    command: Option<&str>,
) -> Result<Shell> {
    within_limit(auth, connect(jumps, endpoint, auth, known, size, command)).await
}

/// Connects and signs in like [`open_shell_through`], but starts no shell:
/// the connection is for other channels, such as SFTP. It stays open for as
/// long as the returned handle, or a copy of it, does.
pub async fn open_connection_through(
    jumps: &[Hop],
    endpoint: &Endpoint,
    auth: &Auth,
    known: KnownHosts,
) -> Result<Connection> {
    let attempt = async {
        let (session, tunnel, details) = reach(jumps, endpoint, auth, known).await?;
        Ok(shell::connection(session, tunnel, details))
    };
    within_limit(auth, attempt).await
}

/// Waits for an attempt, up to the connect time limit.
async fn within_limit<T>(auth: &Auth, attempt: impl Future<Output = Result<T>>) -> Result<T> {
    // Typing a one-time code takes the user longer than any fixed limit.
    if matches!(auth, Auth::Interactive { .. }) {
        return attempt.await;
    }
    match tokio::time::timeout(CONNECT_TIMEOUT, attempt).await {
        Ok(result) => result,
        Err(_) => Err(Error::TimedOut(CONNECT_TIMEOUT.as_secs())),
    }
}

async fn connect(
    jumps: &[Hop],
    endpoint: &Endpoint,
    auth: &Auth,
    known: KnownHosts,
    size: TerminalSize,
    command: Option<&str>,
) -> Result<Shell> {
    let (session, tunnel, details) = reach(jumps, endpoint, auth, known).await?;
    let channel = session.channel_open_session().await?;
    let (columns, lines) = (u32::from(size.columns), u32::from(size.lines));
    channel
        .request_pty(false, TERMINAL_TYPE, columns, lines, 0, 0, &[])
        .await?;
    match command {
        Some(command) => channel.exec(false, in_login_shell(command)).await?,
        None => channel.request_shell(false).await?,
    }

    Ok(shell::start(session, tunnel, channel, details))
}

/// `command` run by the user's own shell as a login, interactive shell, so it finds programs
/// the way a typed command does: a plain exec request skips `.profile` and `.bashrc`, and
/// `herdr` in `~/.local/bin` would be "not found" (exit status 127).
fn in_login_shell(command: &str) -> String {
    let quoted = command.replace('\'', r"'\''");
    format!("exec \"$SHELL\" -l -i -c '{quoted}'")
}

/// The signed-in connection to the target, with those to the jump hosts under it
/// and what was learned about the server.
type SignedIn = (
    client::Handle<Handler>,
    Vec<client::Handle<Handler>>,
    Learned,
);

async fn reach(
    jumps: &[Hop],
    endpoint: &Endpoint,
    auth: &Auth,
    known: KnownHosts,
) -> Result<SignedIn> {
    let tunnel = connect_hops(jumps, &known).await?;
    let details = Learned::default();
    let session = establish(tunnel.last(), endpoint, auth, known, Arc::clone(&details))
        .await
        .map_err(|error| match (jumps.last(), error) {
            (Some(last), Error::ForwardingRefused { .. }) => Error::ForwardingRefused {
                host: last.endpoint.host.clone(),
            },
            (_, error) => error,
        })?;
    Ok((session, tunnel, details))
}

/// Connects to each of `hops` in turn, the first directly and every next one
/// through the one before it. The returned connections must be kept open for
/// as long as the last one is used.
pub(super) async fn connect_hops(
    hops: &[Hop],
    known: &KnownHosts,
) -> Result<Vec<client::Handle<Handler>>> {
    let mut connected: Vec<client::Handle<Handler>> = Vec::new();
    for (index, hop) in hops.iter().enumerate() {
        let session = establish(
            connected.last(),
            &hop.endpoint,
            &hop.auth,
            known.clone(),
            Learned::default(),
        )
        .await
        .map_err(|error| {
            // A refused relay is the doing of the host before this one.
            let relay = index.checked_sub(1).map(|before| &hops[before].endpoint);
            on_jump(&hop.endpoint, relay, error)
        })?;
        debug_assert_eq!(connected.len(), index);
        connected.push(session);
    }
    Ok(connected)
}

/// Says which jump host a failure belongs to. A host-key question already
/// names its host and must reach the user as it is.
///
/// `relay` is the jump host before this one, which carried the connection.
fn on_jump(endpoint: &Endpoint, relay: Option<&Endpoint>, error: Error) -> Error {
    match (error, relay) {
        (error @ (Error::UnknownHostKey(_) | Error::HostKeyChanged(_)), _) => error,
        (Error::ForwardingRefused { .. }, Some(relay)) => Error::ForwardingRefused {
            host: relay.host.clone(),
        },
        (other, _) => Error::Jump {
            host: endpoint.host.clone(),
            reason: Box::new(other),
        },
    }
}

/// Reaches `endpoint` (directly, or from the server `through`), checks its
/// key and signs in.
pub(super) async fn establish(
    through: Option<&client::Handle<Handler>>,
    endpoint: &Endpoint,
    auth: &Auth,
    known: KnownHosts,
    details: Learned,
) -> Result<client::Handle<Handler>> {
    let authorities = host_certificate::load(&known);
    // A certificate is asked for only from a server an authority covers; every other
    // server keeps showing its plain key, which is accepted one host at a time.
    let mut preferred = client::Config::default().preferred;
    if host_certificate::any_covers(&authorities, endpoint) {
        preferred.host_key_certificates = preferred.key.clone();
    }
    let config = Arc::new(client::Config {
        keepalive_interval: Some(KEEPALIVE),
        preferred,
        ..client::Config::default()
    });
    let refusal = Refusal::default();
    let handler = Handler {
        endpoint: endpoint.clone(),
        known,
        refusal: Arc::clone(&refusal),
        details: Arc::clone(&details),
        authorities,
    };

    let handshake = match through {
        None => {
            let tcp = dial(endpoint).await?;
            if let Ok(mut details) = details.lock() {
                details.peer = tcp.peer_addr().ok();
            }
            client::connect_stream(config, tcp, handler).await
        }
        Some(jump) => {
            // The jump host opens the TCP connection for us and relays it.
            let channel = jump
                .channel_open_direct_tcpip(
                    endpoint.host.clone(),
                    u32::from(endpoint.port),
                    LOCAL_ORIGIN,
                    0,
                )
                .await
                .map_err(|error| match error {
                    // The refusal is the jump host's, not the target's.
                    russh::Error::ChannelOpenFailure(
                        russh::ChannelOpenFailure::AdministrativelyProhibited,
                    ) => Error::ForwardingRefused {
                        host: String::new(),
                    },
                    other => unreachable(endpoint, other),
                })?;
            client::connect_stream(config, channel.into_stream(), handler).await
        }
    };
    let mut session = match handshake {
        Ok(session) => session,
        Err(error) => {
            // A refused host key surfaces as a generic error; report the real reason.
            let refused = refusal.lock().ok().and_then(|mut refusal| refusal.take());
            return Err(refused.unwrap_or_else(|| error.into()));
        }
    };

    sign_in(&mut session, auth).await?;
    Ok(session)
}

async fn dial(endpoint: &Endpoint) -> Result<TcpStream> {
    let tcp = TcpStream::connect((endpoint.host.as_str(), endpoint.port))
        .await
        .map_err(|error| unreachable(endpoint, error))?;
    // Each key press goes out at once instead of waiting for the one before to be confirmed.
    // Without this the connection still works, only slower.
    let _ = tcp.set_nodelay(true);
    Ok(tcp)
}

fn unreachable(endpoint: &Endpoint, error: impl std::fmt::Display) -> Error {
    Error::Unreachable {
        host: endpoint.host.clone(),
        port: endpoint.port,
        reason: error.to_string(),
    }
}

async fn sign_in(session: &mut client::Handle<Handler>, auth: &Auth) -> Result<()> {
    let outcome = match auth {
        Auth::Password { username, password } => {
            session
                .authenticate_password(username, password.expose())
                .await?
        }
        Auth::Agent { username, socket } => {
            return sign_in_with_agent(session, username, socket.as_deref()).await;
        }
        Auth::Interactive {
            username,
            challenges,
        } => return sign_in_interactively(session, username, challenges).await,
        Auth::KeyFile {
            username,
            path,
            passphrase,
        } => {
            let passphrase = passphrase.as_ref().map(|secret| secret.expose());
            let key =
                russh::keys::load_secret_key(path, passphrase).map_err(|error| match error {
                    russh::keys::Error::KeyIsEncrypted => Error::KeyLocked(path.clone()),
                    // The library does not say "needs a passphrase" for PuTTY keys.
                    _ if passphrase.is_none() && is_encrypted_putty_key(path) => {
                        Error::KeyLocked(path.clone())
                    }
                    other => Error::KeyFile {
                        path: path.clone(),
                        reason: other.to_string(),
                    },
                })?;
            // RSA keys sign with the strongest hash the server announced.
            let hash = session.best_supported_rsa_hash().await?.flatten();
            let key = PrivateKeyWithHashAlg::new(Arc::new(key), hash);
            session.authenticate_publickey(username, key).await?
        }
    };

    if outcome.success() {
        Ok(())
    } else {
        Err(Error::AuthRefused)
    }
}

/// Offers the agent's keys to the server one by one; the first it accepts signs us in.
async fn sign_in_with_agent(
    session: &mut client::Handle<Handler>,
    username: &str,
    socket: Option<&Path>,
) -> Result<()> {
    #[cfg(unix)]
    {
        let client = match socket {
            Some(path) => AgentClient::connect_uds(path).await,
            None => AgentClient::connect_env().await,
        };
        let client = client.map_err(|error| Error::AgentUnavailable(error.to_string()))?;
        offer_keys(session, username, client).await
    }
    #[cfg(windows)]
    {
        const OPENSSH_PIPE: &str = r"\\.\pipe\openssh-ssh-agent";
        let pipe = socket.map_or(OPENSSH_PIPE.as_ref(), |path| path.as_os_str());
        match AgentClient::connect_named_pipe(pipe).await {
            Ok(client) => offer_keys(session, username, client).await,
            Err(pipe_error) => {
                // Pageant is PuTTY's agent; it has no socket, so only without an explicit one.
                if socket.is_some() {
                    return Err(Error::AgentUnavailable(pipe_error.to_string()));
                }
                let client = AgentClient::connect_pageant()
                    .await
                    .map_err(|_| Error::AgentUnavailable(pipe_error.to_string()))?;
                offer_keys(session, username, client).await
            }
        }
    }
}

async fn offer_keys<S>(
    session: &mut client::Handle<Handler>,
    username: &str,
    mut agent: AgentClient<S>,
) -> Result<()>
where
    S: russh::keys::agent::client::AgentStream + Unpin + Send + 'static,
{
    let identities = agent
        .request_identities()
        .await
        .map_err(|error| Error::AgentUnavailable(error.to_string()))?;
    if identities.is_empty() {
        return Err(Error::AgentEmpty);
    }
    // RSA keys sign with the strongest hash the server announced.
    let hash = session.best_supported_rsa_hash().await?.flatten();

    for identity in identities {
        // Certificates are not supported; plain keys only.
        let russh::keys::agent::AgentIdentity::PublicKey { key, .. } = identity else {
            continue;
        };
        let outcome = session
            .authenticate_publickey_with(username, key, hash, &mut agent)
            .await
            .map_err(|error| Error::AgentUnavailable(error.to_string()))?;
        if outcome.success() {
            return Ok(());
        }
    }
    Err(Error::AuthRefused)
}

/// Answers the server's questions one round at a time until it lets us in.
async fn sign_in_interactively(
    session: &mut client::Handle<Handler>,
    username: &str,
    challenges: &mpsc::Sender<Challenge>,
) -> Result<()> {
    let mut response = session
        .authenticate_keyboard_interactive_start(username, None)
        .await?;
    loop {
        match response {
            KeyboardInteractiveAuthResponse::Success => return Ok(()),
            KeyboardInteractiveAuthResponse::Failure { .. } => return Err(Error::AuthRefused),
            KeyboardInteractiveAuthResponse::InfoRequest {
                name,
                instructions,
                prompts,
            } => {
                // A round without questions only wants an empty acknowledgement.
                let answers = if prompts.is_empty() {
                    Vec::new()
                } else {
                    ask(challenges, name, instructions, prompts).await?
                };
                let answers = answers
                    .iter()
                    .map(|answer| answer.expose().to_string())
                    .collect();
                response = session
                    .authenticate_keyboard_interactive_respond(answers)
                    .await?;
            }
        }
    }
}

/// Hands one round of questions to the user and waits for the answers.
async fn ask(
    challenges: &mpsc::Sender<Challenge>,
    name: String,
    instructions: String,
    prompts: Vec<russh::client::Prompt>,
) -> Result<Vec<Secret>> {
    let (reply, answers) = oneshot::channel();
    let prompts = prompts
        .into_iter()
        .map(|prompt| Prompt {
            text: prompt.prompt,
            echo: prompt.echo,
        })
        .collect();
    let challenge = Challenge {
        name,
        instructions,
        prompts,
        reply,
    };
    challenges
        .send(challenge)
        .await
        .map_err(|_| Error::SignInCancelled)?;
    answers.await.map_err(|_| Error::SignInCancelled)
}

/// Whether the file is a PuTTY key (`.ppk`) that is encrypted.
fn is_encrypted_putty_key(path: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    text.starts_with("PuTTY-User-Key-File-")
        && text
            .lines()
            .any(|line| line.starts_with("Encryption:") && !line.contains("none"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_handed_to_the_login_shell_in_one_piece() {
        assert_eq!(
            in_login_shell("tmux new -A -s main"),
            r#"exec "$SHELL" -l -i -c 'tmux new -A -s main'"#
        );
    }

    #[test]
    fn a_single_quote_in_a_command_is_escaped() {
        assert_eq!(
            in_login_shell("echo 'hi'"),
            r#"exec "$SHELL" -l -i -c 'echo '\''hi'\'''"#
        );
    }

    #[tokio::test]
    async fn key_presses_are_not_held_back() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = Endpoint {
            host: "127.0.0.1".to_string(),
            port: listener.local_addr().unwrap().port(),
        };

        assert!(dial(&endpoint).await.unwrap().nodelay().unwrap());
    }
}
