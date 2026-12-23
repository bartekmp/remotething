//! Tests of `vnc_tab.rs`.

use iced::keyboard::key::{Code, Named, NativeCode};
use remotething_core::{Credential, Protocol, Quality, Store};
use remotething_remote::ssh::{Endpoint, HostKey};
use remotething_secrets::{KnownHosts, MemoryStore, SecretStore};

use super::*;

struct Fixture {
    _directory: tempfile::TempDir,
    store: Store,
    secrets: Arc<dyn SecretStore>,
    known_hosts: KnownHosts,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let known_hosts = KnownHosts::load(&directory.path().join("known_hosts.toml")).unwrap();
        Self {
            _directory: directory,
            store: Store::default(),
            secrets: Arc::new(MemoryStore::new()),
            known_hosts,
        }
    }

    fn with_credential(mut self, kind: CredentialKind) -> Self {
        self.store.credentials.push(Credential {
            id: "cred".to_string(),
            name: "Screen".to_string(),
            username: None,
            domain: None,
            kind,
            key_file: None,
        });
        self
    }

    fn context(&mut self) -> Context<'_> {
        Context {
            store: &self.store,
            secrets: &self.secrets,
            known_hosts: &mut self.known_hosts,
        }
    }

    fn start(&mut self, credential: Option<&str>) -> State {
        let connection = ResolvedConnection {
            terminal_theme: None,
            remote_command: None,
            id: "tv".to_string(),
            name: "tv".to_string(),
            protocol: Protocol::Vnc,
            host: "tv.example.net".to_string(),
            port: 5900,
            credential: credential.map(str::to_string),
            jump: None,
            forwards: Vec::new(),
            local: remotething_core::LocalSettings::default(),
            desktop_quality: Quality::Balanced,
            desktop_clipboard: true,
            program_tab_name: None,
        };
        State::start(connection, &self.context()).0
    }

    fn send(&mut self, state: &mut State, message: Message) {
        let _ = update(state, message, &mut self.context());
    }
}

fn info() -> Info {
    Info {
        peer: None,
        security: "test",
        encodings: "test",
        colours: "test",
    }
}

fn nothing() -> Physical {
    Physical::Unidentified(NativeCode::Unidentified)
}

#[test]
fn without_a_credential_the_connection_is_tried_with_no_password() {
    let mut fixture = Fixture::new();

    let state = fixture.start(None);

    assert!(matches!(state.stage, Stage::Connecting));
}

#[test]
fn a_password_credential_reads_the_stored_password_first() {
    let mut fixture = Fixture::new().with_credential(CredentialKind::Password);

    let state = fixture.start(Some("cred"));

    assert!(matches!(state.stage, Stage::LoadingSecret));
}

#[test]
fn a_stored_password_goes_straight_to_connecting() {
    let mut fixture = Fixture::new().with_credential(CredentialKind::Password);
    let mut state = fixture.start(Some("cred"));

    let sealed = Sealed(Some(Secret::new("pw".to_string())));
    fixture.send(&mut state, Message::SecretLoaded(Ok(sealed)));

    assert!(matches!(state.stage, Stage::Connecting));
}

#[test]
fn an_ask_every_time_credential_shows_the_form() {
    let mut fixture = Fixture::new().with_credential(CredentialKind::Ask);

    let state = fixture.start(Some("cred"));

    assert!(matches!(&state.stage, Stage::Asking(form) if form.note.is_none()));
}

#[test]
fn an_ssh_only_credential_ends_with_an_explanation() {
    let mut fixture = Fixture::new().with_credential(CredentialKind::Agent);

    let state = fixture.start(Some("cred"));

    assert!(matches!(state.stage, Stage::Ended(_)));
}

#[test]
fn a_server_that_wants_a_password_gets_a_form() {
    let mut fixture = Fixture::new();
    let mut state = fixture.start(None);

    fixture.send(&mut state, Message::Opened(Err(Failure::PasswordNeeded)));

    assert!(matches!(&state.stage, Stage::Asking(form) if form.note.is_some()));
}

#[test]
fn a_refused_password_shows_the_form_again_and_forgets_the_password() {
    let mut fixture = Fixture::new().with_credential(CredentialKind::Password);
    let mut state = fixture.start(Some("cred"));
    let sealed = Sealed(Some(Secret::new("pw".to_string())));
    fixture.send(&mut state, Message::SecretLoaded(Ok(sealed)));

    fixture.send(&mut state, Message::Opened(Err(Failure::WrongPassword)));

    assert!(matches!(&state.stage, Stage::Asking(form) if form.note.is_some()));
    assert!(state.password.is_none());
}

#[test]
fn a_typed_password_is_used_to_connect() {
    let mut fixture = Fixture::new().with_credential(CredentialKind::Ask);
    let mut state = fixture.start(Some("cred"));

    fixture.send(
        &mut state,
        Message::PasswordChanged(Hidden("pw".to_string())),
    );
    fixture.send(&mut state, Message::Submitted);

    assert!(matches!(state.stage, Stage::Connecting));
    assert!(state.password.is_some());
}

#[test]
fn another_failure_ends_the_session_with_its_reason() {
    let mut fixture = Fixture::new();
    let mut state = fixture.start(None);

    fixture.send(
        &mut state,
        Message::Opened(Err(Failure::Other("no route".to_string()))),
    );

    assert!(matches!(&state.stage, Stage::Ended(reason) if reason == "no route"));
}

#[test]
fn the_end_of_the_session_is_shown_with_its_reason() {
    let mut fixture = Fixture::new();
    let mut state = fixture.start(None);
    let _input = state.connect_for_test(info());

    fixture.send(&mut state, Message::Closed(Some("lost".to_string())));

    assert!(matches!(&state.stage, Stage::Ended(reason) if reason == "lost"));
}

#[test]
fn pointer_input_carries_the_last_position_to_presses() {
    let mut fixture = Fixture::new();
    let mut state = fixture.start(None);
    let mut input = state.connect_for_test(info());

    fixture.send(&mut state, Message::Moved(30, 40));
    fixture.send(&mut state, Message::Button(Button::Left, true));
    fixture.send(&mut state, Message::Wheel(120));

    assert_eq!(
        input.try_recv().unwrap(),
        Input::MouseMoved { x: 30, y: 40 }
    );
    assert_eq!(
        input.try_recv().unwrap(),
        Input::Button {
            button: Button::Left,
            pressed: true,
            x: 30,
            y: 40
        }
    );
    assert_eq!(
        input.try_recv().unwrap(),
        Input::Wheel {
            delta: 120,
            x: 30,
            y: 40
        }
    );
}

#[test]
fn a_key_sends_its_character_and_its_release_lets_go_of_the_same_one() {
    let mut fixture = Fixture::new();
    let mut state = fixture.start(None);
    let mut input = state.connect_for_test(info());
    let key = Key::Character("a".into());
    let physical = Physical::Code(Code::KeyA);

    // Shift went up before the letter did: the release still lets go of `A`.
    state.key(&key, physical, Some("A"), true);
    state.key(&Key::Character("a".into()), physical, None, false);

    assert_eq!(
        input.try_recv().unwrap(),
        Input::Key {
            keysym: 0x41,
            pressed: true
        }
    );
    assert_eq!(
        input.try_recv().unwrap(),
        Input::Key {
            keysym: 0x41,
            pressed: false
        }
    );
}

#[test]
fn a_release_without_a_press_sends_nothing() {
    let mut fixture = Fixture::new();
    let mut state = fixture.start(None);
    let mut input = state.connect_for_test(info());

    state.key(&Key::Named(Named::Enter), nothing(), None, false);

    assert!(input.try_recv().is_err());
}

#[test]
fn a_key_without_a_keysym_is_not_sent() {
    let mut fixture = Fixture::new();
    let mut state = fixture.start(None);
    let mut input = state.connect_for_test(info());

    state.key(&Key::Unidentified, nothing(), None, true);

    assert!(input.try_recv().is_err());
}

#[test]
fn a_new_local_clipboard_text_is_offered_once_and_not_after_it_came_from_the_server() {
    let mut fixture = Fixture::new();
    let mut state = fixture.start(None);
    let mut input = state.connect_for_test(info());

    state.local_clipboard("hello".to_string());
    state.local_clipboard("hello".to_string());
    fixture.send(&mut state, Message::Clipboard("from afar".to_string()));
    state.local_clipboard("from afar".to_string());

    assert_eq!(
        input.try_recv().unwrap(),
        Input::Clipboard("hello".to_string())
    );
    assert!(input.try_recv().is_err());
}

#[test]
fn stats_become_a_reading() {
    let mut fixture = Fixture::new();
    let mut state = fixture.start(None);
    let _input = state.connect_for_test(info());

    fixture.send(
        &mut state,
        Message::Stats(Stats {
            received: 2000,
            sent: 100,
            frames: 30,
        }),
    );

    let Stage::Connected(live) = &state.stage else {
        panic!("not connected");
    };
    let totals = live.meter.reading.unwrap().totals;
    assert_eq!((totals.received, totals.sent), (2000, 100));
}

#[test]
fn an_empty_pointer_from_the_server_keeps_the_local_one_so_the_user_is_not_left_blind() {
    let mut fixture = Fixture::new();
    let mut state = fixture.start(None);
    let _input = state.connect_for_test(info());

    fixture.send(&mut state, Message::Cursor(None));

    assert!(matches!(&state.stage, Stage::Connected(live) if !live.cursor.hides_local()));
}

fn tunnelled(fixture: &mut Fixture) -> ResolvedConnection {
    fixture.store = toml::from_str(
        r#"
        [[credential]]
        id = "ops"
        name = "Ops"
        username = "ops"
        kind = "password"

        [[connection]]
        id = "bastion"
        name = "bastion"
        protocol = "ssh"
        host = "bastion.example.net"
        credential = "ops"
        "#,
    )
    .unwrap();
    ResolvedConnection {
        terminal_theme: None,
        remote_command: None,
        id: "tv".to_string(),
        name: "tv".to_string(),
        protocol: Protocol::Vnc,
        host: "tv.internal".to_string(),
        port: 5900,
        credential: None,
        jump: Some("bastion".to_string()),
        forwards: Vec::new(),
        local: remotething_core::LocalSettings::default(),
        desktop_quality: Quality::Balanced,
        desktop_clipboard: true,
        program_tab_name: None,
    }
}

fn jump_key() -> HostKey {
    HostKey {
        endpoint: Endpoint {
            host: "bastion.example.net".to_string(),
            port: 22,
        },
        key: "ssh-ed25519 AAAATEST".to_string(),
        fingerprint: "SHA256:test".to_string(),
    }
}

#[test]
fn a_tunnelled_connection_first_loads_the_secrets_of_the_ssh_servers() {
    let mut fixture = Fixture::new();
    let connection = tunnelled(&mut fixture);

    let (state, _) = State::start(connection, &fixture.context());

    assert!(matches!(state.stage, Stage::LoadingSecret));
}

#[test]
fn once_the_ssh_servers_are_ready_the_connection_is_made() {
    let mut fixture = Fixture::new();
    let connection = tunnelled(&mut fixture);
    let (mut state, _) = State::start(connection, &fixture.context());

    fixture.send(
        &mut state,
        Message::JumpsLoaded(Ok(SealedJumps(Vec::new()))),
    );

    assert!(matches!(state.stage, Stage::Connecting));
}

#[test]
fn an_ssh_server_without_a_usable_credential_ends_the_session_naming_it() {
    let mut fixture = Fixture::new();
    let mut connection = tunnelled(&mut fixture);
    fixture.store.credentials.clear();
    fixture.store.connections[0].settings.credential = None;
    connection.jump = Some("bastion".to_string());

    let (state, _) = State::start(connection, &fixture.context());

    assert!(matches!(&state.stage, Stage::Ended(reason) if reason.contains("bastion")));
}

#[test]
fn an_unknown_key_on_the_way_is_asked_about_and_saved_for_that_server() {
    let mut fixture = Fixture::new();
    let connection = tunnelled(&mut fixture);
    let (mut state, _) = State::start(connection, &fixture.context());
    let failure = Failure::HostKey {
        key: jump_key(),
        changed: false,
    };

    fixture.send(&mut state, Message::Opened(Err(failure)));
    assert!(matches!(state.stage, Stage::HostKey { changed: false, .. }));
    fixture.send(&mut state, Message::TrustPressed);

    assert!(matches!(state.stage, Stage::Connecting));
    let verdict = fixture
        .known_hosts
        .check("bastion.example.net", 22, "ssh-ed25519 AAAATEST");
    assert_eq!(verdict, remotething_secrets::HostKeyVerdict::Trusted);
}

#[test]
fn a_failed_screenshot_says_why() {
    let mut fixture = Fixture::new();
    let mut state = fixture.start(None);
    let _input = state.connect_for_test(info());

    fixture.send(
        &mut state,
        Message::ScreenshotSaved(Err("disk full".to_string())),
    );

    let Stage::Connected(live) = &state.stage else {
        panic!("not connected");
    };
    let note = live.note.as_ref().and_then(Note::current).unwrap();
    assert!(note.contains("disk full"), "{note}");
}

#[test]
fn a_settled_tab_size_is_offered_to_the_session_which_decides_whether_the_server_can_follow() {
    let mut fixture = Fixture::new();
    let mut state = fixture.start(None);
    let mut input = state.connect_for_test(info());
    let room = iced::Size::new(800.0, 600.0);

    // Still moving: nothing is asked.
    fixture.send(&mut state, Message::AreaChanged(room));
    assert!(input.try_recv().is_err());

    // The size that settled is not the current one: asked for.
    fixture.send(&mut state, Message::AreaSettled(room));
    assert_eq!(
        input.try_recv().unwrap(),
        Input::Resize {
            width: 800,
            height: 600
        }
    );

    // A size that was replaced by a newer one is ignored.
    fixture.send(
        &mut state,
        Message::AreaSettled(iced::Size::new(900.0, 700.0)),
    );
    assert!(input.try_recv().is_err());

    // The desktop already has the size of the room.
    fixture.send(
        &mut state,
        Message::Frame(crate::picture::Picture::new(
            800,
            600,
            vec![0; 800 * 600 * 4],
        )),
    );
    fixture.send(&mut state, Message::AreaSettled(room));
    assert!(input.try_recv().is_err());
}

#[test]
fn the_details_know_whether_the_server_can_resize() {
    let mut fixture = Fixture::new();
    let mut state = fixture.start(None);
    let _input = state.connect_for_test(info());
    let resizable =
        |state: &State| matches!(&state.stage, Stage::Connected(live) if live.resizable);

    assert!(!resizable(&state));
    fixture.send(&mut state, Message::Resizable);
    assert!(resizable(&state));
}

#[test]
fn nothing_is_shared_by_itself_when_the_clipboard_is_off() {
    let mut fixture = Fixture::new();
    let mut state = fixture.start(None);
    state.connection.desktop_clipboard = false;
    let mut input = state.connect_for_test(info());

    state.local_clipboard("my password".to_string());
    assert!(input.try_recv().is_err());

    let text = update(
        &mut state,
        Message::Clipboard("from afar".to_string()),
        &mut fixture.context(),
    );
    assert_eq!(text.units(), 0);
    // Nothing is kept either: there is no Clipboard panel to show it.
    assert!(state.clips.history.is_empty());
    assert!(crate::vnc_view::shared_clips(&state).is_none());
}
