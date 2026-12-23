//! A drop-down for a setting that a folder can set for what is inside it.
//!
//! The first entry leaves the choice open and says what applies then.

use std::fmt;

use crate::i18n::fl;

/// One entry: a value, or `None` to leave the choice to the folder or the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingChoice<T> {
    pub value: Option<T>,
    label: String,
}

impl<T> fmt::Display for SettingChoice<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label)
    }
}

/// The open entry, naming what applies (`inherited`), then every value.
pub(crate) fn choices<T: Copy>(
    values: &[T],
    label: fn(T) -> String,
    inherited: T,
    in_folder: bool,
) -> Vec<SettingChoice<T>> {
    let open = SettingChoice {
        value: None,
        label: open_label(in_folder, label(inherited)),
    };
    let set = values.iter().map(|value| SettingChoice {
        value: Some(*value),
        label: label(*value),
    });
    std::iter::once(open).chain(set).collect()
}

/// "From folder (On)" for an item in a folder, "Default (On)" at the top level.
pub(crate) fn open_label(in_folder: bool, value: String) -> String {
    if in_folder {
        fl!("choice-from-folder", value = value)
    } else {
        fl!("choice-default", value = value)
    }
}

pub(crate) fn on_off(on: bool) -> String {
    if on {
        fl!("choice-on")
    } else {
        fl!("choice-off")
    }
}

/// What a terminal's tab is named after: the running program, or the connection.
pub(crate) fn tab_name(program: bool) -> String {
    if program {
        fl!("tab-name-program")
    } else {
        fl!("tab-name-connection")
    }
}
