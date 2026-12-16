// Copyright (c) 2026 onyks-os
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A text buffer for passwords whose bytes are cleared, all of them.
//!
//! A plain `String` moves to a bigger buffer when it grows, and frees the old
//! one without clearing it: `Zeroizing<String>` would clear only the last
//! buffer, and the first characters typed would stay in freed memory.
//! [`SecretText`] reserves [`SecretText::CAPACITY`] bytes up front and never
//! goes past them, so its buffer never moves, and `Zeroizing` clears it all
//! when the buffer is dropped.
//!
//! egui's `TextEdit` still makes short-lived copies of the text, such as its
//! undo history; the app clears the field's state when a dialog closes, and
//! the zeroing allocator in `main.rs` clears those copies when they are freed.

use std::any::TypeId;
use std::fmt;
use std::ops::Range;

use eframe::egui::{self, text::CharIndex};
use zeroize::Zeroizing;

/// A password being typed, in a buffer that never moves and is cleared on drop.
pub struct SecretText(Zeroizing<String>);

impl SecretText {
    /// The most bytes a password can have. Characters can take 1 to 4 bytes,
    /// so this is 256 ASCII characters, or fewer accented ones.
    pub const CAPACITY: usize = 256;

    #[must_use]
    pub fn new() -> Self {
        SecretText(Zeroizing::new(String::with_capacity(Self::CAPACITY)))
    }

    /// The password, for encrypting or decrypting. Borrowed, never copied.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Default for SecretText {
    fn default() -> Self {
        SecretText::new()
    }
}

/// Never prints the password, not even in a debug log.
impl fmt::Debug for SecretText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretText(***)")
    }
}

/// Two passwords match if they have the same text, as the CLI checks.
impl PartialEq for SecretText {
    fn eq(&self, other: &Self) -> bool {
        self.expose() == other.expose()
    }
}

/// How many whole characters of `text`, from the start, fit in `room` bytes:
/// returns their length in bytes and their number. A character is never
/// split, so the cut always falls on a character boundary.
fn fitting(text: &str, room: usize) -> (usize, usize) {
    let mut bytes = 0;
    let mut chars = 0;
    for c in text.chars() {
        if bytes + c.len_utf8() > room {
            break;
        }
        bytes += c.len_utf8();
        chars += 1;
    }
    (bytes, chars)
}

/// egui counts positions in characters; `String` counts in bytes. Each method
/// converts with `byte_index_from_char_index` before touching the `String`.
impl egui::TextBuffer for SecretText {
    fn is_mutable(&self) -> bool {
        true
    }

    fn as_str(&self) -> &str {
        &self.0
    }

    /// Inserts as much of `text` as fits in the reserved buffer, and returns
    /// how many characters were inserted, so egui moves the cursor by that.
    fn insert_text(&mut self, text: &str, char_index: CharIndex) -> usize {
        let room = Self::CAPACITY.saturating_sub(self.0.len());
        let (bytes, chars) = fitting(text, room);
        let at = self.byte_index_from_char_index(char_index).0;
        self.0.insert_str(at, &text[..bytes]);
        chars
    }

    /// Removes a range of characters. `drain` moves the bytes after it back
    /// inside the same buffer; it never allocates.
    fn delete_char_range(&mut self, char_range: Range<CharIndex>) {
        let start = self.byte_index_from_char_index(char_range.start).0;
        let end = self.byte_index_from_char_index(char_range.end).0;
        if start < end {
            self.0.drain(start..end);
        }
    }

    /// Empties the text and keeps the buffer, without the default's detour.
    fn clear(&mut self) {
        self.0.clear();
    }

    /// The default would copy the password into a new `String` that nobody
    /// clears. Nothing in the app takes the password this way, so this only
    /// clears it and returns an empty `String`.
    fn take(&mut self) -> String {
        self.0.clear();
        String::new()
    }

    fn type_id(&self) -> TypeId {
        TypeId::of::<Self>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::TextBuffer as _;

    #[test]
    fn the_buffer_never_moves_and_stops_at_the_capacity() {
        let mut secret = SecretText::new();
        let start = secret.as_str().as_ptr();
        for i in 0..300 {
            secret.insert_text("a", CharIndex(i));
        }
        assert_eq!(secret.as_str().len(), SecretText::CAPACITY);
        assert_eq!(secret.as_str().as_ptr(), start);
        assert_eq!(secret.insert_text("b", CharIndex(0)), 0);
    }

    #[test]
    fn inserting_counts_characters_not_bytes() {
        let mut secret = SecretText::new();
        assert_eq!(secret.insert_text("caf", CharIndex(0)), 3);
        assert_eq!(secret.insert_text("é!", CharIndex(3)), 2);
        assert_eq!(secret.insert_text("x", CharIndex(4)), 1);
        assert_eq!(secret.expose(), "caféx!");
    }

    #[test]
    fn a_character_that_does_not_fit_is_left_out_whole() {
        let mut secret = SecretText::new();
        let filler = "a".repeat(SecretText::CAPACITY - 1);
        secret.insert_text(&filler, CharIndex(0));
        // "é" is 2 bytes and only 1 is left: it is not split in half.
        assert_eq!(
            secret.insert_text("é", CharIndex(SecretText::CAPACITY - 1)),
            0
        );
        assert_eq!(secret.as_str().len(), SecretText::CAPACITY - 1);
    }

    #[test]
    fn deleting_uses_characters_and_keeps_the_buffer() {
        let mut secret = SecretText::new();
        secret.insert_text("aébc", CharIndex(0));
        let start = secret.as_str().as_ptr();
        secret.delete_char_range(CharIndex(1)..CharIndex(3));
        assert_eq!(secret.expose(), "ac");
        assert_eq!(secret.as_str().as_ptr(), start);
        secret.clear();
        assert!(secret.is_empty());
        assert_eq!(secret.take(), "");
    }

    #[test]
    fn debug_never_shows_the_password() {
        let mut secret = SecretText::new();
        secret.insert_text("hunter2", CharIndex(0));
        assert_eq!(format!("{secret:?}"), "SecretText(***)");
    }

    #[test]
    fn works_as_a_password_field() {
        let mut secret = SecretText::new();
        let context = egui::Context::default();
        let mut output = context.run_ui(egui::RawInput::default(), |ui| {
            ui.add(egui::TextEdit::singleline(&mut secret).password(true));
        });
        // The test has no GPU to upload the font textures to.
        output.textures_delta.clear();
    }
}
