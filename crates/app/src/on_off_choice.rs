//! A setting that is on, off or inherited, as the user picks it.

use std::fmt;

use crate::i18n::fl;

/// On or off in a drop-down, or "inherit" when neither is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OnOffChoice(pub Option<bool>);

pub(crate) const CHOICES: [OnOffChoice; 3] = [
    OnOffChoice(None),
    OnOffChoice(Some(true)),
    OnOffChoice(Some(false)),
];

impl fmt::Display for OnOffChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self.0 {
            None => fl!("properties-inherit"),
            Some(true) => fl!("choice-on"),
            Some(false) => fl!("choice-off"),
        };
        formatter.write_str(&label)
    }
}
