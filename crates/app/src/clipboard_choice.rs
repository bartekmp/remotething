//! Whether a remote desktop shares the clipboard, as the user picks it.

use std::fmt;

use crate::i18n::fl;

/// On or off in a drop-down, or "inherit" when neither is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipboardChoice(pub Option<bool>);

pub(crate) const CHOICES: [ClipboardChoice; 3] = [
    ClipboardChoice(None),
    ClipboardChoice(Some(true)),
    ClipboardChoice(Some(false)),
];

impl fmt::Display for ClipboardChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self.0 {
            None => fl!("properties-inherit"),
            Some(true) => fl!("clipboard-shared"),
            Some(false) => fl!("clipboard-not-shared"),
        };
        formatter.write_str(&label)
    }
}
