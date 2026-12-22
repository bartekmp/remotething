//! Finding a web address in the text of a terminal line.

use std::ops::Range;

/// An address and the characters of the line it covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub columns: Range<usize>,
    pub address: String,
}

/// Characters that end an address.
fn ends_address(c: char) -> bool {
    c.is_whitespace() || c == '\0' || "<>\"'`|{}\\^".contains(c)
}

/// The `http://` or `https://` address that covers `column` of this line, when there is one.
pub fn at(line: &[char], column: usize) -> Option<Link> {
    if column >= line.len() || ends_address(line[column]) {
        return None;
    }
    let mut start = column;
    while start > 0 && !ends_address(line[start - 1]) {
        start -= 1;
    }
    let mut end = column + 1;
    while end < line.len() && !ends_address(line[end]) {
        end += 1;
    }
    let word: String = line[start..end].iter().collect();
    let chars: Vec<char> = word.chars().collect();

    // The address starts at the last scheme at or before the clicked character.
    let scheme_start = (0..=column - start)
        .rev()
        .find(|&i| is_scheme_at(&chars, i))?;
    let address: String = chars[scheme_start..].iter().collect();
    let address = trim_end(&address);
    let rest = address.split_once("://")?.1;
    let length = address.chars().count();
    if rest.is_empty() || column - start >= scheme_start + length {
        return None;
    }
    let first = start + scheme_start;
    Some(Link {
        columns: first..first + length,
        address: address.to_string(),
    })
}

fn is_scheme_at(chars: &[char], at: usize) -> bool {
    let text: String = chars[at..].iter().collect();
    text.starts_with("http://") || text.starts_with("https://")
}

/// Drops the punctuation that follows an address in a sentence, and a closing bracket
/// that has no opening one in it.
fn trim_end(address: &str) -> &str {
    let mut address = address;
    loop {
        let Some(last) = address.chars().last() else {
            return address;
        };
        let opens = |open: char| address.chars().filter(|&c| c == open).count();
        let closes = |close: char| address.chars().filter(|&c| c == close).count();
        let unmatched = match last {
            ')' => closes(')') > opens('('),
            ']' => closes(']') > opens('['),
            '.' | ',' | ';' | ':' | '!' | '?' => true,
            _ => false,
        };
        if !unmatched {
            return address;
        }
        address = &address[..address.len() - last.len_utf8()];
    }
}

#[cfg(test)]
#[path = "terminal_link_tests.rs"]
mod tests;
