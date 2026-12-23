//! The heart of Remotething: what a connection is, how folders pass settings
//! down to it, and how the whole tree is stored on disk.
//!
//! Nothing here touches the network, the keyring or the UI.

mod config;
mod edit;
mod error;
mod exchange;
mod forward;
mod inherit;
mod merge;
mod model;
mod order;
mod pick;
mod putty;
mod quick;
mod remove;
mod validate;
mod wsl;

pub use config::write_atomically;
pub use error::Error;
pub use exchange::ImportSummary;
pub use forward::{BadForward, Forward, ForwardKind, format_forwards, parse_forwards};
pub use inherit::ResolvedConnection;
pub use merge::Saved;
pub use model::{
    Connection, Credential, CredentialKind, DesktopSettings, Folder, LocalSettings, Protocol,
    Quality, Settings, Store,
};
pub use order::Direction;
pub use putty::{
    ImportPlan, PlannedConnection, PuttySession, Skipped, decode_name, decode_reg_bytes, parse_reg,
    parse_session_file, plan as plan_putty_import, unreadable,
};
pub use quick::{QuickTarget, parse_quick};
pub use wsl::{
    PlannedWsl, WslDistro, WslImported, WslPlan, WslRunner, WslSkipped, decode_wsl_output,
    discover as discover_wsl, parse_names, plan_wsl,
};

/// The result type used across this crate.
pub type Result<T> = std::result::Result<T, Error>;
