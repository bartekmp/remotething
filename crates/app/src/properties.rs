//! The panel on the right: edit the selected folder or connection.

use std::fmt;
use std::path::PathBuf;

use iced::widget::{button, column, container, row, scrollable, text};
use iced::{Element, Length};
use remotething_core::{
    Credential, CredentialKind, Forward, LocalSettings, Protocol, Quality, Settings, Store,
    format_forwards, parse_forwards,
};
use remotething_secrets::Secret;

use crate::credentials::Hidden;
use crate::i18n::fl;
use crate::icons;
use crate::local_shell;
use crate::quality_choice;
use crate::setting_choice::{self, SettingChoice};
use crate::theme;
use crate::tree::{Selection, protocol_label};

/// Space kept free beside the fields for the scrollbar of the panel.
const SCROLLBAR_ROOM: f32 = 14.0;

/// Space between fields, and above and below the line between groups.
const FIELD_GAP: f32 = 12.0;
/// The name field, to put the cursor there for a new item.
pub const NAME_INPUT: &str = "properties-name";

const PROTOCOLS: [ProtocolChoice; 10] = [
    ProtocolChoice(Protocol::Ssh),
    ProtocolChoice(Protocol::Sftp),
    ProtocolChoice(Protocol::Ftp),
    ProtocolChoice(Protocol::Ftps),
    ProtocolChoice(Protocol::Smb),
    ProtocolChoice(Protocol::Nfs),
    ProtocolChoice(Protocol::Wsl),
    ProtocolChoice(Protocol::Local),
    ProtocolChoice(Protocol::Rdp),
    ProtocolChoice(Protocol::Vnc),
];

/// The fields as typed, before they are checked and written to the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub name: String,
    /// Connections only.
    pub host: String,
    /// Connections only.
    pub protocol: Protocol,
    /// Empty means "inherit".
    pub port: String,
    pub parent: Option<String>,
    pub credential: Option<String>,
    pub jump: Option<String>,
    /// The terminal colour theme. `None` follows the app's, or the folder's.
    pub terminal_theme: Option<String>,
    /// SSH only: a command to run instead of the login shell. Empty means "inherit".
    pub remote_command: String,
    /// Local port forwards as typed, `local:host:port` separated by commas. Empty means "inherit".
    pub forwards: String,
    /// RDP only. `None` means "inherit".
    pub desktop_quality: Option<Quality>,
    pub desktop_clipboard: Option<bool>,
    pub program_tab_name: Option<bool>,
    /// Local shells only. Empty means the home folder.
    pub directory: String,
    /// Local shells only, as typed: `-l --rcfile "my rc"`.
    pub arguments: String,
    /// Local shells only, as typed: `LANG=pl_PL.UTF-8 EDITOR=vim`.
    pub environment: String,
    /// `None` means the default icon for the kind of item.
    pub icon: Option<String>,
    /// The user name of a password typed here to be saved as a credential. Connections only.
    pub new_username: String,
    /// A password typed here; saving makes it a credential of its own, with no detour through
    /// the credentials screen. Empty means none. With a key, it is the passphrase.
    pub new_password: Hidden,
    /// How to sign in with what is typed here: a password or a private key.
    pub new_kind: CredentialKind,
    /// The private key file as typed. Empty means the default key in `~/.ssh`.
    pub new_key_file: String,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// An icon from the grid, or `None` for the default.
    IconPicked(Option<&'static str>),
    NameChanged(String),
    HostChanged(String),
    PortChanged(String),
    ProtocolPicked(ProtocolChoice),
    ParentPicked(Choice),
    CredentialPicked(Choice),
    JumpPicked(Choice),
    TerminalThemePicked(Choice),
    ForwardsChanged(String),
    RemoteCommandChanged(String),
    DirectoryChanged(String),
    ArgumentsChanged(String),
    EnvironmentChanged(String),
    ShellPicked(ShellChoice),
    NewUsernameChanged(String),
    NewPasswordChanged(Hidden),
    NewKindPicked(LoginChoice),
    NewKeyFileChanged(String),
    BrowseKeyPressed,
    /// The file chosen in the dialog; `None` when it was cancelled.
    KeyFilePicked(Option<PathBuf>),
    QualityPicked(Option<Quality>),
    ClipboardPicked(Option<bool>),
    ProgramTabNamePicked(Option<bool>),
    SavePressed,
    DeletePressed,
}

/// What the panel asks the window to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Save,
    Delete,
    /// Show the dialog that chooses a private key file.
    PickKeyFile,
}

/// The ways to sign in that can be set up right in the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoginChoice(CredentialKind);

const LOGINS: [LoginChoice; 2] = [
    LoginChoice(CredentialKind::Password),
    LoginChoice(CredentialKind::PrivateKey),
];

impl fmt::Display for LoginChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self.0 {
            CredentialKind::PrivateKey => fl!("kind-private-key"),
            _ => fl!("kind-password"),
        };
        formatter.write_str(&label)
    }
}

/// An entry in a drop-down: an id, or `None` for "top level" or "inherit".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    id: Option<String>,
    label: String,
}

impl fmt::Display for Choice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label)
    }
}

/// A shell found on this machine, for the drop-down beside the shell's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellChoice(String);

impl fmt::Display for ShellChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProtocolChoice(Protocol);

impl fmt::Display for ProtocolChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&protocol_label(self.0))
    }
}

impl Draft {
    /// Empties the host while it still holds the example of a new connection. The field shows
    /// the example as a hint instead.
    pub(crate) fn clear_example_host(&mut self) {
        if self.host == fl!("tree-new-connection-host") {
            self.host.clear();
        }
    }

    /// The current values of the selected item, or `None` if it no longer exists.
    pub fn load(store: &Store, selection: &Selection) -> Option<Draft> {
        match selection {
            Selection::Folder(id) => {
                let folder = store.folders.iter().find(|folder| &folder.id == id)?;
                Some(Draft::new(
                    &folder.name,
                    "",
                    Protocol::Ssh,
                    &folder.parent,
                    &folder.settings,
                    &folder.icon,
                ))
            }
            Selection::Connection(id) => {
                let connection = store.connections.iter().find(|c| &c.id == id)?;
                Some(Draft::new(
                    &connection.name,
                    &connection.host,
                    connection.protocol,
                    &connection.parent,
                    &connection.settings,
                    &connection.icon,
                ))
            }
        }
    }

    fn new(
        name: &str,
        host: &str,
        protocol: Protocol,
        parent: &Option<String>,
        settings: &Settings,
        icon: &Option<String>,
    ) -> Draft {
        Draft {
            name: name.to_string(),
            host: host.to_string(),
            protocol,
            port: settings
                .port
                .map(|port| port.to_string())
                .unwrap_or_default(),
            parent: parent.clone(),
            credential: settings.credential.clone(),
            jump: settings.jump.clone(),
            terminal_theme: settings.terminal_theme.clone(),
            remote_command: settings.remote_command.clone().unwrap_or_default(),
            forwards: format_forwards(&settings.forwards),
            directory: settings.local.directory.clone().unwrap_or_default(),
            arguments: local_shell::join_words(&settings.local.arguments),
            environment: local_shell::format_environment(&settings.local.environment),
            desktop_quality: settings.desktop.quality,
            desktop_clipboard: settings.desktop.clipboard,
            program_tab_name: settings.program_tab_name,
            icon: icon.clone(),
            new_username: String::new(),
            new_password: Hidden(String::new()),
            new_kind: CredentialKind::Password,
            new_key_file: String::new(),
        }
    }

    /// Returns a copy of the store with this draft written into the selected item.
    ///
    /// Nothing is changed when a field is invalid or the result would not validate.
    #[cfg(test)]
    pub fn apply(&self, store: &Store, selection: &Selection) -> Result<Store, String> {
        self.apply_with_password(store, selection)
            .map(|saved| saved.store)
    }

    /// Like `apply`, and when a password was typed for a connection that has no credential, adds
    /// a credential for it and links the connection to it. The secret is handed back to be
    /// stored; the file only ever holds the credential's description.
    pub fn apply_with_password(
        &self,
        store: &Store,
        selection: &Selection,
    ) -> Result<Saved, String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(fl!("properties-error-name"));
        }
        let port = parse_port(&self.port)?;
        let forwards = parse_forwards(&self.forwards)
            .map_err(|bad| fl!("properties-error-forwards", text = bad.0))?;
        let local = self.local_settings()?;

        let mut updated = store.clone();
        let mut login_for = None;
        match selection {
            Selection::Folder(id) => {
                let folder = updated.folders.iter_mut().find(|folder| &folder.id == id);
                if let Some(folder) = folder {
                    folder.name = name.to_string();
                    folder.parent = self.parent.clone();
                    folder.icon = self.icon.clone();
                    self.write_settings(&mut folder.settings, port, &forwards);
                    // Folders have no fields for a shell: what they hold stays.
                }
            }
            Selection::Connection(id) => {
                let host = self.host.trim();
                // A local shell with no name is the user's own.
                if host.is_empty() && self.protocol != Protocol::Local {
                    return Err(fl!("properties-error-host"));
                }
                let connection = updated.connections.iter_mut().find(|c| &c.id == id);
                if let Some(connection) = connection {
                    connection.name = name.to_string();
                    connection.host = host.to_string();
                    connection.protocol = self.protocol;
                    connection.parent = self.parent.clone();
                    connection.icon = self.icon.clone();
                    self.write_settings(&mut connection.settings, port, &forwards);
                    connection.settings.local = local;
                    if self.credential.is_none() && self.has_new_login() {
                        login_for = Some(connection.id.clone());
                    }
                }
            }
        }

        let secret =
            login_for.and_then(|connection_id| self.add_credential(&mut updated, &connection_id));
        updated.validate().map_err(|error| error.to_string())?;
        Ok(Saved {
            store: updated,
            secret,
        })
    }

    /// Whether something was typed that makes a credential: a password, or for a key the user,
    /// the file or a passphrase.
    fn has_new_login(&self) -> bool {
        match self.new_kind {
            CredentialKind::PrivateKey => {
                !self.new_username.trim().is_empty()
                    || !self.new_key_file.trim().is_empty()
                    || !self.new_password.0.is_empty()
            }
            _ => !self.new_password.0.is_empty(),
        }
    }

    /// Adds a credential named after the connection for what was typed, and links the
    /// connection to it. Returns its id and the secret, when there is one to keep.
    fn add_credential(&self, store: &mut Store, connection_id: &str) -> Option<(String, Secret)> {
        let name = self.name.trim().to_string();
        let username = Some(self.new_username.trim().to_string()).filter(|user| !user.is_empty());
        let id = store.new_credential_id(&name);
        let kind = self.new_kind;
        let key_file = (kind == CredentialKind::PrivateKey)
            .then(|| self.new_key_file.trim())
            .filter(|path| !path.is_empty())
            .map(PathBuf::from);
        store.credentials.push(Credential {
            id: id.clone(),
            name,
            username,
            domain: None,
            kind,
            key_file,
        });
        let connection = store
            .connections
            .iter_mut()
            .find(|connection| connection.id == connection_id)?;
        connection.settings.credential = Some(id.clone());
        let has_secret = !self.new_password.0.is_empty();
        has_secret.then(|| (id, Secret::new(self.new_password.0.clone())))
    }

    /// What the shell fields say, or nothing when this is not a local shell.
    fn local_settings(&self) -> Result<LocalSettings, String> {
        if self.protocol != Protocol::Local {
            return Ok(LocalSettings::default());
        }
        let directory = Some(self.directory.trim().to_string()).filter(|text| !text.is_empty());
        let arguments = local_shell::split_words(&self.arguments)
            .map_err(|_| fl!("properties-error-arguments"))?;
        let environment = local_shell::parse_environment(&self.environment)
            .map_err(|bad| fl!("properties-error-environment", text = bad))?;
        Ok(LocalSettings {
            directory,
            arguments,
            environment,
        })
    }

    fn write_settings(&self, settings: &mut Settings, port: Option<u16>, forwards: &[Forward]) {
        settings.port = port;
        settings.forwards = forwards.to_vec();
        settings.credential = self.credential.clone();
        settings.jump = self.jump.clone();
        settings.terminal_theme = self.terminal_theme.clone();
        let command = self.remote_command.trim();
        settings.remote_command = (!command.is_empty()).then(|| command.to_string());
        settings.desktop.quality = self.desktop_quality;
        settings.desktop.clipboard = self.desktop_clipboard;
        settings.program_tab_name = self.program_tab_name;
    }
}

/// What saving a draft produced.
pub struct Saved {
    /// The tree with the draft written into it.
    pub store: Store,
    /// The id and secret of a credential made for a typed password, to put in the secret store.
    pub secret: Option<(String, Secret)>,
}

/// Empty means "not set"; anything else must be a valid, non-zero port.
fn parse_port(text: &str) -> Result<Option<u16>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    match text.parse::<u16>() {
        Ok(port) if port > 0 => Ok(Some(port)),
        _ => Err(fl!("properties-error-port")),
    }
}

pub fn update(draft: &mut Draft, message: Message) -> Option<Event> {
    match message {
        Message::IconPicked(name) => draft.icon = name.map(str::to_string),
        Message::NameChanged(name) => draft.name = name,
        Message::HostChanged(host) => draft.host = host,
        Message::PortChanged(port) => draft.port = port,
        Message::ProtocolPicked(choice) => {
            draft.protocol = choice.0;
            // The address a new connection starts with means nothing as a shell.
            if choice.0 == Protocol::Local {
                draft.clear_example_host();
            }
        }
        Message::ParentPicked(choice) => draft.parent = choice.id,
        Message::CredentialPicked(choice) => draft.credential = choice.id,
        Message::JumpPicked(choice) => draft.jump = choice.id,
        Message::TerminalThemePicked(choice) => draft.terminal_theme = choice.id,
        Message::ForwardsChanged(text) => draft.forwards = text,
        Message::RemoteCommandChanged(text) => draft.remote_command = text,
        Message::DirectoryChanged(text) => draft.directory = text,
        Message::ArgumentsChanged(text) => draft.arguments = text,
        Message::EnvironmentChanged(text) => draft.environment = text,
        Message::ShellPicked(choice) => draft.host = choice.0,
        Message::NewUsernameChanged(user) => draft.new_username = user,
        Message::NewPasswordChanged(password) => draft.new_password = password,
        Message::NewKindPicked(choice) => draft.new_kind = choice.0,
        Message::NewKeyFileChanged(path) => draft.new_key_file = path,
        Message::BrowseKeyPressed => return Some(Event::PickKeyFile),
        Message::KeyFilePicked(Some(path)) => draft.new_key_file = path.display().to_string(),
        Message::KeyFilePicked(None) => {}
        Message::QualityPicked(choice) => draft.desktop_quality = choice,
        Message::ClipboardPicked(choice) => draft.desktop_clipboard = choice,
        Message::ProgramTabNamePicked(choice) => draft.program_tab_name = choice,
        Message::SavePressed => return Some(Event::Save),
        Message::DeletePressed => return Some(Event::Delete),
    }
    None
}

pub fn view<'a>(
    draft: Option<&'a Draft>,
    store: &'a Store,
    selection: Option<&'a Selection>,
    terminal_themes: &[String],
) -> Element<'a, Message> {
    let (Some(draft), Some(selection)) = (draft, selection) else {
        return text(fl!("properties-empty"))
            .style(theme::secondary_text)
            .into();
    };
    let is_connection = matches!(selection, Selection::Connection(_));
    // What applies where the item leaves a choice open.
    let in_folder = draft.parent.is_some();
    let inherited = store.inherited(draft.parent.as_deref());

    // Groups of fields, told apart by a faint line: the item, its sign-in, its options, its icon.
    let mut fields = column![].spacing(FIELD_GAP);

    fields = fields.push(labelled(
        fl!("properties-name"),
        theme::input("", &draft.name)
            .id(NAME_INPUT)
            .on_input(Message::NameChanged),
    ));

    let is_local = is_connection && draft.protocol == Protocol::Local;
    let protocol = labelled(
        fl!("properties-protocol"),
        theme::pick(
            PROTOCOLS,
            Some(ProtocolChoice(draft.protocol)),
            Message::ProtocolPicked,
        ),
    );
    if is_local {
        // The protocol decides what the fields below it mean, so it comes first.
        fields = fields.push(protocol);
        fields = fields.push(shell_fields(draft));
    } else if is_connection {
        fields = fields.push(labelled(
            fl!("properties-host"),
            theme::input(&fl!("tree-new-connection-host"), &draft.host)
                .on_input(Message::HostChanged),
        ));
        fields = fields.push(protocol);
    }

    // A shell on this machine has no address, sign-in or tunnel.
    if !is_local {
        fields = fields.push(labelled(
            fl!("properties-port"),
            theme::input(&fl!("properties-port-inherit"), &draft.port)
                .on_input(Message::PortChanged),
        ));
    }
    fields = fields.push(choice_field(
        fl!("properties-parent"),
        parent_choices(store, selection),
        &draft.parent,
        Message::ParentPicked,
    ));
    if !is_local {
        fields = fields.push(theme::horizontal_divider());
        fields = fields.push(choice_field(
            fl!("properties-credential"),
            credential_choices(store, &inherited, in_folder),
            &draft.credential,
            Message::CredentialPicked,
        ));
        // With no credential chosen, a password can be typed right here.
        if is_connection && draft.credential.is_none() {
            fields = fields.push(save_login(draft));
        }
        fields = fields.push(choice_field(
            fl!("properties-jump"),
            jump_choices(store, selection, &inherited, in_folder),
            &draft.jump,
            Message::JumpPicked,
        ));
        fields = fields.push(theme::horizontal_divider());
        fields = fields.push(labelled(
            fl!("properties-forwards"),
            theme::input(&fl!("properties-forwards-hint"), &draft.forwards)
                .on_input(Message::ForwardsChanged),
        ));
        // Folders can set it for the connections inside; a connection only if it is an SSH terminal.
        if !is_connection || draft.protocol == Protocol::Ssh {
            fields = fields.push(labelled(
                fl!("properties-remote-command"),
                theme::input(
                    &fl!("properties-remote-command-hint"),
                    &draft.remote_command,
                )
                .on_input(Message::RemoteCommandChanged),
            ));
        }
        // Folders can set it for the connections inside; a connection only if it is a remote desktop.
        if !is_connection || draft.protocol.is_desktop() {
            fields = fields.push(setting_field(
                fl!("properties-quality"),
                setting_choice::choices(
                    &quality_choice::PRESETS,
                    quality_choice::label,
                    inherited.desktop.quality.unwrap_or_default(),
                    in_folder,
                ),
                draft.desktop_quality,
                Message::QualityPicked,
            ));
            fields = fields.push(setting_field(
                fl!("properties-clipboard"),
                setting_choice::choices(
                    &[true, false],
                    setting_choice::on_off,
                    inherited.desktop.clipboard.unwrap_or(true),
                    in_folder,
                ),
                draft.desktop_clipboard,
                Message::ClipboardPicked,
            ));
        }
    }

    // Folders can set it for the connections inside; only a terminal has colours.
    let has_terminal = matches!(
        draft.protocol,
        Protocol::Ssh | Protocol::Wsl | Protocol::Local
    );
    if !is_connection || has_terminal {
        // Local shells have no options above, so the line is drawn here for them.
        if is_local {
            fields = fields.push(theme::horizontal_divider());
        }
        fields = fields.push(choice_field(
            fl!("properties-terminal-theme"),
            terminal_theme_choices(terminal_themes, &draft.terminal_theme),
            &draft.terminal_theme,
            Message::TerminalThemePicked,
        ));
        fields = fields.push(setting_field(
            fl!("tab-name"),
            setting_choice::choices(
                &[false, true],
                setting_choice::tab_name,
                inherited
                    .program_tab_name
                    .unwrap_or_else(crate::features::program_tab_names),
                in_folder,
            ),
            draft.program_tab_name,
            Message::ProgramTabNamePicked,
        ));
    }

    // The picker is big and rarely needed, so it comes after the fields people fill in.
    let default_icon = match selection {
        Selection::Folder(_) => icons::for_folder(None),
        Selection::Connection(_) => icons::for_connection(None, draft.protocol),
    };
    fields = fields.push(theme::horizontal_divider());
    fields = fields.push(labelled(
        fl!("properties-icon"),
        icons::grid(draft.icon.as_deref(), default_icon, Message::IconPicked),
    ));

    let buttons = row![
        button(text(fl!("properties-save")))
            .style(theme::primary)
            .on_press(Message::SavePressed),
        button(text(fl!("properties-delete")))
            .style(theme::danger)
            .on_press(Message::DeletePressed),
    ]
    .spacing(8);

    // The fields scroll; the buttons stay in reach below them.
    column![
        // Room on the right, so the scrollbar does not sit on the fields.
        scrollable(
            container(fields.width(Length::Fill)).padding(iced::Padding {
                right: SCROLLBAR_ROOM,
                ..iced::Padding::ZERO
            })
        )
        .height(Length::Fill),
        buttons
    ]
    .spacing(theme::GAP)
    .into()
}

/// What a local shell is started with: which, with what, where and with which variables.
fn shell_fields(draft: &Draft) -> Element<'_, Message> {
    let installed: Vec<ShellChoice> = local_shell::installed()
        .iter()
        .cloned()
        .map(ShellChoice)
        .collect();
    column![
        labelled(
            fl!("properties-shell"),
            column![
                theme::input(&fl!("properties-shell-default"), &draft.host)
                    .on_input(Message::HostChanged),
                // A chooser, not a second value: picking fills in the field above.
                theme::pick(installed, None::<ShellChoice>, Message::ShellPicked)
                    .placeholder(fl!("properties-shell-detected"))
                    .width(Length::Fill),
            ]
            .spacing(4),
        ),
        labelled(
            fl!("properties-arguments"),
            theme::input(&fl!("properties-arguments-hint"), &draft.arguments)
                .on_input(Message::ArgumentsChanged),
        ),
        labelled(
            fl!("properties-directory"),
            theme::input(&fl!("properties-directory-hint"), &draft.directory)
                .on_input(Message::DirectoryChanged),
        ),
        labelled(
            fl!("properties-environment"),
            theme::input(&fl!("properties-environment-hint"), &draft.environment)
                .on_input(Message::EnvironmentChanged),
        ),
    ]
    .spacing(10)
    .into()
}

/// The fields for a login to be saved for this connection, so a credential need not be made
/// first: a password, or a private key.
fn save_login(draft: &Draft) -> Element<'_, Message> {
    let is_key = draft.new_kind == CredentialKind::PrivateKey;
    let mut fields = column![
        text(fl!("properties-save-password"))
            .size(theme::TEXT_SMALL)
            .style(theme::secondary_text),
        theme::pick(
            LOGINS,
            Some(LoginChoice(draft.new_kind)),
            Message::NewKindPicked
        )
        .width(Length::Fill),
        theme::input(&fl!("properties-save-password-user"), &draft.new_username)
            .on_input(Message::NewUsernameChanged),
    ]
    .spacing(4);
    if is_key {
        fields = fields.push(
            row![
                theme::input(&fl!("properties-key-file-hint"), &draft.new_key_file)
                    .on_input(Message::NewKeyFileChanged),
                button(text(fl!("properties-key-browse")))
                    .style(theme::pill)
                    .on_press(Message::BrowseKeyPressed),
            ]
            .spacing(6),
        );
    }
    let secret_hint = if is_key {
        fl!("properties-key-passphrase")
    } else {
        fl!("properties-save-password-secret")
    };
    let note = if is_key {
        fl!("properties-key-note")
    } else {
        fl!("properties-save-password-note")
    };
    fields
        .push(
            theme::input(&secret_hint, &draft.new_password.0)
                .secure(true)
                .on_input(|typed| Message::NewPasswordChanged(Hidden(typed))),
        )
        .push(
            text(note)
                .size(theme::TEXT_SMALL)
                .style(theme::secondary_text),
        )
        .into()
}

fn labelled<'a>(label: String, field: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    column![
        text(label)
            .size(theme::TEXT_SMALL)
            .style(theme::secondary_text),
        field.into()
    ]
    .spacing(2)
    .into()
}

fn choice_field<'a>(
    label: String,
    choices: Vec<Choice>,
    selected_id: &Option<String>,
    on_pick: fn(Choice) -> Message,
) -> Element<'a, Message> {
    let selected = choices
        .iter()
        .find(|choice| &choice.id == selected_id)
        .cloned();
    labelled(
        label,
        theme::pick(choices, selected, on_pick).width(Length::Fill),
    )
}

/// A drop-down for a setting that a folder can set for what is inside it.
fn setting_field<'a, T: Copy + PartialEq + 'a>(
    label: String,
    choices: Vec<SettingChoice<T>>,
    selected: Option<T>,
    on_pick: fn(Option<T>) -> Message,
) -> Element<'a, Message> {
    let selected = choices
        .iter()
        .find(|choice| choice.value == selected)
        .cloned();
    labelled(
        label,
        theme::pick(choices, selected, move |choice: SettingChoice<T>| {
            on_pick(choice.value)
        })
        .width(Length::Fill),
    )
}

fn parent_choices(store: &Store, selection: &Selection) -> Vec<Choice> {
    let mut choices = vec![Choice {
        id: None,
        label: fl!("properties-top-level"),
    }];
    for folder in &store.folders {
        // A folder cannot be its own parent.
        if selection == &Selection::Folder(folder.id.clone()) {
            continue;
        }
        choices.push(Choice {
            id: Some(folder.id.clone()),
            label: folder.name.clone(),
        });
    }
    choices
}

fn credential_choices(store: &Store, inherited: &Settings, in_folder: bool) -> Vec<Choice> {
    let name = store
        .credentials
        .iter()
        .find(|credential| Some(&credential.id) == inherited.credential.as_ref())
        .map(|credential| credential.name.clone());
    let mut choices = vec![open_choice(in_folder, name)];
    for credential in &store.credentials {
        choices.push(Choice {
            id: Some(credential.id.clone()),
            label: credential.name.clone(),
        });
    }
    choices
}

fn jump_choices(
    store: &Store,
    selection: &Selection,
    inherited: &Settings,
    in_folder: bool,
) -> Vec<Choice> {
    let name = store
        .connections
        .iter()
        .find(|connection| Some(&connection.id) == inherited.jump.as_ref())
        .map(|connection| connection.name.clone());
    let mut choices = vec![open_choice(in_folder, name)];
    for connection in &store.connections {
        // A connection cannot tunnel through itself.
        if selection == &Selection::Connection(connection.id.clone()) {
            continue;
        }
        choices.push(Choice {
            id: Some(connection.id.clone()),
            label: connection.name.clone(),
        });
    }
    choices
}

/// "Default", then every theme there is. A theme that was deleted but is still named stays in
/// the list, so the field does not go blank.
fn terminal_theme_choices(names: &[String], current: &Option<String>) -> Vec<Choice> {
    let mut choices = vec![Choice {
        id: None,
        label: fl!("terminal-theme-default"),
    }];
    let missing = current.iter().filter(|name| !names.contains(name));
    for name in names.iter().chain(missing) {
        choices.push(Choice {
            id: Some(name.clone()),
            label: name.clone(),
        });
    }
    choices
}

/// The entry that leaves the choice open, with the name of what applies then, if anything.
fn open_choice(in_folder: bool, name: Option<String>) -> Choice {
    let value = name.unwrap_or_else(|| fl!("choice-none"));
    Choice {
        id: None,
        label: setting_choice::open_label(in_folder, value),
    }
}

#[cfg(test)]
#[path = "properties_tests.rs"]
mod tests;
