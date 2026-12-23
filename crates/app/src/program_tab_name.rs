//! The name of a tab after the program that runs in its terminal.
//!
//! A shell on this machine tells which program is in front. Over SSH only the title that the
//! remote shell or program sets is known.

use crate::features;
use crate::session::{Stage, State};

/// The most characters taken from a title. The tab cuts it shorter; the hint shows all of it.
pub(crate) const PROGRAM_NAME_LIMIT: usize = 80;

impl State {
    /// The running program, when the tab is to be named after it and it is known.
    pub(crate) fn program_tab_name(&self) -> Option<String> {
        let is_on = self
            .connection
            .program_tab_name
            .unwrap_or_else(features::program_tab_names);
        let Stage::Connected(live) = &self.stage else {
            return None;
        };
        if !is_on {
            return None;
        }
        let name = live.foreground.clone().or_else(|| live.screen.title())?;
        clean_title(&name)
    }
}

/// A title without characters that are invisible or reorder the text, as a server can send
/// anything. `None` when nothing is left.
pub(crate) fn clean_title(title: &str) -> Option<String> {
    let is_hidden = |character: char| {
        character.is_control()
            || matches!(
                character,
                '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'
            )
    };
    let shown: String = title
        .chars()
        .filter(|character| !is_hidden(*character))
        .collect();
    let cut: String = shown.trim().chars().take(PROGRAM_NAME_LIMIT).collect();
    (!cut.is_empty()).then_some(cut)
}
