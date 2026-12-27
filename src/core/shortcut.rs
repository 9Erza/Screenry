// SPDX-License-Identifier: GPL-3.0-only
//! A keyboard shortcut and its text, e.g. "Ctrl+Alt+1".

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// The virtual key code of Windows.
    pub key: u8,
}

const NAMED: [(u8, &str); 11] = [
    (0x13, "Pause"),
    (0x21, "PageUp"),
    (0x22, "PageDown"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (0x2D, "Insert"),
    (0x2E, "Delete"),
];

const F1: u8 = 0x70;
const NUM0: u8 = 0x60;

fn key_name(key: u8) -> Option<String> {
    match key {
        b'0'..=b'9' | b'A'..=b'Z' => Some(char::from(key).to_string()),
        NUM0..=0x69 => Some(format!("Num{}", key - NUM0)),
        F1..=0x87 => Some(format!("F{}", key - F1 + 1)),
        _ => NAMED.iter().find(|n| n.0 == key).map(|n| n.1.to_owned()),
    }
}

impl Shortcut {
    /// A key with a name, and not one that would get in the way of typing.
    pub fn new(ctrl: bool, alt: bool, shift: bool, win: bool, key: u8) -> Option<Self> {
        key_name(key)?;
        let function = (F1..=0x87).contains(&key);
        (ctrl || alt || win || function).then_some(Self {
            ctrl,
            alt,
            shift,
            win,
            key,
        })
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut parts: Vec<&str> = text.split('+').collect();
        let name = parts.pop()?;
        let key = (0..=u8::MAX).find(|&k| key_name(k).is_some_and(|n| n == name))?;
        let known = |p: &&str| ["Ctrl", "Alt", "Shift", "Win"].contains(p);
        if !parts.iter().all(known) {
            return None;
        }
        let has = |part| parts.contains(&part);
        Self::new(has("Ctrl"), has("Alt"), has("Shift"), has("Win"), key)
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let held = [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
            (self.win, "Win+"),
        ];
        for (on, name) in held {
            if on {
                f.write_str(name)?;
            }
        }
        f.write_str(&key_name(self.key).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_back() {
        for text in [
            "Ctrl+Alt+0",
            "Ctrl+Alt+Shift+F12",
            "F9",
            "Win+Num3",
            "Alt+PageUp",
        ] {
            assert_eq!(
                Shortcut::parse(text).map(|s| s.to_string()),
                Some(text.into())
            );
        }
        for bad in ["", "A", "Shift+A", "Ctrl+", "Ctrl+Escape", "Meta+A"] {
            assert_eq!(Shortcut::parse(bad), None, "{bad}");
        }
    }
}
