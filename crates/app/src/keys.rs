//! Turns key presses into the bytes a remote shell expects.

use iced::keyboard::key::Named;
use iced::keyboard::{Key, Modifiers};

/// The bytes for a key press, or `None` for keys a terminal does not send.
///
/// `application_cursor` is the mode full-screen programs switch on to get
/// arrow keys in a different form.
pub fn to_bytes(
    key: &Key,
    modifiers: Modifiers,
    text: Option<&str>,
    application_cursor: bool,
) -> Option<Vec<u8>> {
    if let Key::Named(named) = key
        && let Some(bytes) = modified_arrow(*named, modifiers)
    {
        return Some(bytes.into_bytes());
    }

    if let Key::Named(named) = key
        && let Some(bytes) = named_key(*named, application_cursor)
    {
        return Some(bytes.to_vec());
    }

    if modifiers.control()
        && let Key::Character(character) = key
    {
        return control_code(character.chars().next()?).map(|code| vec![code]);
    }

    let typed = text.filter(|typed| !typed.is_empty())?;
    let mut bytes = Vec::new();
    if modifiers.alt() {
        // Alt is sent as an Escape in front of the key.
        bytes.push(0x1b);
    }
    bytes.extend_from_slice(typed.as_bytes());
    Some(bytes)
}

/// Arrow key presses for the wheel in a full-screen program that does not use the mouse:
/// up for a turn away from the user, one press for each line.
pub fn wheel_arrows(lines: i32, application_cursor: bool) -> Vec<u8> {
    let key = match (lines > 0, application_cursor) {
        (true, false) => &b"\x1b[A"[..],
        (true, true) => b"\x1bOA",
        (false, false) => b"\x1b[B",
        (false, true) => b"\x1bOB",
    };
    key.repeat(lines.unsigned_abs() as usize)
}

/// An arrow pressed with Shift, Alt or Ctrl, as xterm sends it: `Esc [ 1 ; <modifier> <letter>`.
/// Shells and editors read Ctrl+Left and Ctrl+Right as "a word back" and "a word forward".
fn modified_arrow(named: Named, modifiers: Modifiers) -> Option<String> {
    let letter = match named {
        Named::ArrowUp => 'A',
        Named::ArrowDown => 'B',
        Named::ArrowRight => 'C',
        Named::ArrowLeft => 'D',
        _ => return None,
    };
    // The modifier is one more than the sum of Shift 1, Alt 2 and Ctrl 4.
    let mut modifier = 1;
    if modifiers.shift() {
        modifier += 1;
    }
    if modifiers.alt() {
        modifier += 2;
    }
    if modifiers.control() {
        modifier += 4;
    }
    (modifier > 1).then(|| format!("\x1b[1;{modifier}{letter}"))
}

fn named_key(named: Named, application_cursor: bool) -> Option<&'static [u8]> {
    let bytes: &[u8] = match (named, application_cursor) {
        (Named::Enter, _) => b"\r",
        (Named::Backspace, _) => b"\x7f",
        (Named::Tab, _) => b"\t",
        (Named::Escape, _) => b"\x1b",
        (Named::ArrowUp, false) => b"\x1b[A",
        (Named::ArrowDown, false) => b"\x1b[B",
        (Named::ArrowRight, false) => b"\x1b[C",
        (Named::ArrowLeft, false) => b"\x1b[D",
        (Named::ArrowUp, true) => b"\x1bOA",
        (Named::ArrowDown, true) => b"\x1bOB",
        (Named::ArrowRight, true) => b"\x1bOC",
        (Named::ArrowLeft, true) => b"\x1bOD",
        (Named::Home, _) => b"\x1b[H",
        (Named::End, _) => b"\x1b[F",
        (Named::Insert, _) => b"\x1b[2~",
        (Named::Delete, _) => b"\x1b[3~",
        (Named::PageUp, _) => b"\x1b[5~",
        (Named::PageDown, _) => b"\x1b[6~",
        (Named::F1, _) => b"\x1bOP",
        (Named::F2, _) => b"\x1bOQ",
        (Named::F3, _) => b"\x1bOR",
        (Named::F4, _) => b"\x1bOS",
        (Named::F5, _) => b"\x1b[15~",
        (Named::F6, _) => b"\x1b[17~",
        (Named::F7, _) => b"\x1b[18~",
        (Named::F8, _) => b"\x1b[19~",
        (Named::F9, _) => b"\x1b[20~",
        (Named::F10, _) => b"\x1b[21~",
        (Named::F11, _) => b"\x1b[23~",
        (Named::F12, _) => b"\x1b[24~",
        _ => return None,
    };
    Some(bytes)
}

/// Ctrl with a letter is that letter's position in the alphabet; a few symbols have codes too.
fn control_code(character: char) -> Option<u8> {
    match character.to_ascii_lowercase() {
        letter @ 'a'..='z' => Some(letter as u8 - b'a' + 1),
        ' ' | '@' => Some(0),
        '[' => Some(0x1b),
        '\\' => Some(0x1c),
        ']' => Some(0x1d),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn character(text: &str) -> Key {
        Key::Character(text.into())
    }

    #[test]
    fn the_wheel_in_a_full_screen_program_is_arrow_presses() {
        assert_eq!(wheel_arrows(2, false), b"\x1b[A\x1b[A");
        assert_eq!(wheel_arrows(-1, true), b"\x1bOB");
    }

    #[test]
    fn printable_text_passes_through() {
        let bytes = to_bytes(&character("ą"), Modifiers::empty(), Some("ą"), false);

        assert_eq!(bytes, Some("ą".as_bytes().to_vec()));
    }

    #[test]
    fn enter_becomes_carriage_return() {
        let bytes = to_bytes(
            &Key::Named(Named::Enter),
            Modifiers::empty(),
            Some("\r"),
            false,
        );

        assert_eq!(bytes, Some(b"\r".to_vec()));
    }

    #[test]
    fn ctrl_c_becomes_the_interrupt_byte() {
        let bytes = to_bytes(&character("c"), Modifiers::CTRL, Some("\u{3}"), false);

        assert_eq!(bytes, Some(vec![3]));
    }

    #[test]
    fn ctrl_with_a_digit_sends_nothing() {
        assert_eq!(
            to_bytes(&character("1"), Modifiers::CTRL, None, false),
            None
        );
    }

    #[test]
    fn alt_puts_an_escape_in_front() {
        let bytes = to_bytes(&character("b"), Modifiers::ALT, Some("b"), false);

        assert_eq!(bytes, Some(b"\x1bb".to_vec()));
    }

    #[test]
    fn arrows_follow_the_cursor_key_mode() {
        let up = Key::Named(Named::ArrowUp);

        assert_eq!(
            to_bytes(&up, Modifiers::empty(), None, false),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            to_bytes(&up, Modifiers::empty(), None, true),
            Some(b"\x1bOA".to_vec())
        );
    }

    #[test]
    fn ctrl_with_left_or_right_jumps_a_word() {
        let left = Key::Named(Named::ArrowLeft);
        let right = Key::Named(Named::ArrowRight);

        // Application cursor mode does not change the modified form.
        assert_eq!(
            to_bytes(&left, Modifiers::CTRL, None, true),
            Some(b"\x1b[1;5D".to_vec())
        );
        assert_eq!(
            to_bytes(&right, Modifiers::CTRL, None, false),
            Some(b"\x1b[1;5C".to_vec())
        );
    }

    #[test]
    fn arrows_carry_every_modifier() {
        let left = Key::Named(Named::ArrowLeft);

        assert_eq!(
            to_bytes(&left, Modifiers::SHIFT, None, false),
            Some(b"\x1b[1;2D".to_vec())
        );
        assert_eq!(
            to_bytes(&left, Modifiers::ALT, None, false),
            Some(b"\x1b[1;3D".to_vec())
        );
        assert_eq!(
            to_bytes(&left, Modifiers::CTRL | Modifiers::SHIFT, None, false),
            Some(b"\x1b[1;6D".to_vec())
        );
    }

    #[test]
    fn a_modifier_on_its_own_sends_nothing() {
        let shift = Key::Named(Named::Shift);

        assert_eq!(to_bytes(&shift, Modifiers::SHIFT, None, false), None);
    }

    #[test]
    fn the_space_bar_sends_a_space() {
        let space = Key::Named(Named::Space);

        assert_eq!(
            to_bytes(&space, Modifiers::empty(), Some(" "), false),
            Some(b" ".to_vec())
        );
    }
}
