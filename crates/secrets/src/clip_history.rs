//! What was copied inside one connection, kept encrypted in memory only.
//!
//! The key is made for each history and lives as long as it does. This keeps the
//! texts from being read straight out of a memory dump or swap. It does not stop a
//! program that can read this process, because the key is in the same memory.

use std::collections::VecDeque;
use std::time::SystemTime;

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use zeroize::Zeroizing;

/// The most entries kept; the oldest goes first.
pub const MAX_ENTRIES: usize = 50;

/// A text longer than this many bytes is not kept.
pub const MAX_BYTES: usize = 1024 * 1024;

const NONCE_LENGTH: usize = 24;
/// What the cipher adds to a text, to tell when it was altered.
const TAG_LENGTH: usize = 16;

struct Sealed {
    id: u64,
    at: SystemTime,
    characters: usize,
    nonce: [u8; NONCE_LENGTH],
    ciphertext: Vec<u8>,
}

/// What may be shown of an entry without decrypting it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clip {
    /// Unique within its history.
    pub id: u64,
    /// When it was copied.
    pub at: SystemTime,
    /// How many characters the text has.
    pub characters: usize,
}

/// The copies of one connection, newest first. Nothing is ever written to disk.
#[derive(Default)]
pub struct ClipHistory {
    /// Made at the first copy.
    cipher: Option<XChaCha20Poly1305>,
    entries: VecDeque<Sealed>,
    next_id: u64,
}

impl ClipHistory {
    /// Keeps `text` as the newest entry. A text that is already kept moves to the top.
    /// Empty and over-long texts are ignored.
    pub fn push(&mut self, text: &str) {
        if text.is_empty() || text.len() > MAX_BYTES {
            return;
        }
        let same: Option<u64> = self
            .entries
            .iter()
            // Only a text of the same length can be the same: the others stay encrypted.
            .filter(|entry| entry.ciphertext.len() == text.len() + TAG_LENGTH)
            .find(|entry| self.open(entry).is_some_and(|kept| *kept == text))
            .map(|entry| entry.id);
        if let Some(id) = same {
            self.entries.retain(|entry| entry.id != id);
        }
        if let Some(sealed) = self.seal(text) {
            self.entries.push_front(sealed);
            self.entries.truncate(MAX_ENTRIES);
        }
    }

    /// The entries, newest first.
    pub fn clips(&self) -> impl Iterator<Item = Clip> + '_ {
        self.entries.iter().map(|entry| Clip {
            id: entry.id,
            at: entry.at,
            characters: entry.characters,
        })
    }

    /// The text of an entry, wiped from memory when dropped.
    pub fn reveal(&self, id: u64) -> Option<Zeroizing<String>> {
        let entry = self.entries.iter().find(|entry| entry.id == id)?;
        self.open(entry)
    }

    /// How many entries are kept.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether nothing is kept.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Forgets everything, the key included.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.cipher = None;
    }

    /// Nothing is kept when the system has no random bytes to give.
    fn seal(&mut self, text: &str) -> Option<Sealed> {
        if self.cipher.is_none() {
            let mut key = Zeroizing::new([0u8; 32]);
            getrandom::fill(key.as_mut()).ok()?;
            self.cipher = Some(XChaCha20Poly1305::new_from_slice(key.as_ref()).ok()?);
        }
        let mut nonce = [0u8; NONCE_LENGTH];
        getrandom::fill(&mut nonce).ok()?;
        let ciphertext = self
            .cipher
            .as_ref()?
            .encrypt(&XNonce::from(nonce), text.as_bytes())
            .ok()?;
        self.next_id += 1;
        Some(Sealed {
            id: self.next_id,
            at: SystemTime::now(),
            characters: text.chars().count(),
            nonce,
            ciphertext,
        })
    }

    fn open(&self, entry: &Sealed) -> Option<Zeroizing<String>> {
        let plain = self
            .cipher
            .as_ref()?
            .decrypt(&XNonce::from(entry.nonce), entry.ciphertext.as_slice())
            .ok()?;
        String::from_utf8(plain).ok().map(Zeroizing::new)
    }
}

#[cfg(test)]
#[path = "clip_history_tests.rs"]
mod tests;
