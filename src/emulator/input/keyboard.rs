//! Teclas no formato do xterm.

use rats_input::{Chord, Key, Modifiers};

use crate::emulator::grid::Modes;

pub(super) fn encode(chord: Chord, modes: &Modes) -> Option<Vec<u8>> {
    let modifiers = chord.modifiers;
    if modifiers.super_key {
        return None;
    }
    let simple = match chord.key {
        Key::Char(ch) => return character(ch, modifiers),
        Key::Escape => "\x1b",
        Key::Enter if modes.newline => "\r\n",
        Key::Enter => "\r",
        Key::Tab if modifiers.shift => "\x1b[Z",
        Key::Tab => "\t",
        Key::Backspace if modifiers.control => "\x08",
        Key::Backspace => "\x7f",
        Key::Up => return Some(cursor('A', modifiers, modes)),
        Key::Down => return Some(cursor('B', modifiers, modes)),
        Key::Right => return Some(cursor('C', modifiers, modes)),
        Key::Left => return Some(cursor('D', modifiers, modes)),
        Key::Home => return Some(cursor('H', modifiers, modes)),
        Key::End => return Some(cursor('F', modifiers, modes)),
        Key::Insert => return Some(numbered(2, modifiers)),
        Key::Delete => return Some(numbered(3, modifiers)),
        Key::PageUp => return Some(numbered(5, modifiers)),
        Key::PageDown => return Some(numbered(6, modifiers)),
        Key::Function(number) => return function(number, modifiers),
    };
    Some(with_alt(simple, modifiers.alt))
}

/// Só combinações com Control ou Alt. O texto comum chega à parte.
fn character(ch: char, modifiers: Modifiers) -> Option<Vec<u8>> {
    if !modifiers.control && !modifiers.alt {
        return None;
    }
    // A tecla chega em minúscula, com Shift à parte.
    let ch = if modifiers.shift {
        ch.to_ascii_uppercase()
    } else {
        ch
    };
    let ch = if modifiers.control { control(ch) } else { ch };
    Some(with_alt(ch.encode_utf8(&mut [0; 4]), modifiers.alt))
}

/// Caractere de controle de uma tecla. As que não têm um enviam a si mesmas.
fn control(ch: char) -> char {
    let code = match ch {
        'a'..='z' | 'A'..='Z' | '[' | '\\' | ']' | '^' | '_' => ch as u8 & 0x1f,
        ' ' | '@' | '2' => 0x00,
        '3'..='7' => ch as u8 - b'3' + 0x1b,
        '/' => 0x1f,
        '8' | '?' => 0x7f,
        _ => return ch,
    };
    code.into()
}

fn with_alt(text: &str, alt: bool) -> Vec<u8> {
    let prefix = if alt { "\x1b" } else { "" };
    format!("{prefix}{text}").into_bytes()
}

/// Parâmetro dos modificadores, ou `None` se não há nenhum.
fn parameter(modifiers: Modifiers) -> Option<u8> {
    let bits =
        u8::from(modifiers.shift) | u8::from(modifiers.alt) << 1 | u8::from(modifiers.control) << 2;
    (bits != 0).then_some(bits + 1)
}

pub(super) fn cursor(last: char, modifiers: Modifiers, modes: &Modes) -> Vec<u8> {
    match parameter(modifiers) {
        Some(parameter) => format!("\x1b[1;{parameter}{last}"),
        None if modes.application_cursor => format!("\x1bO{last}"),
        None => format!("\x1b[{last}"),
    }
    .into_bytes()
}

fn numbered(number: u8, modifiers: Modifiers) -> Vec<u8> {
    match parameter(modifiers) {
        Some(parameter) => format!("\x1b[{number};{parameter}~"),
        None => format!("\x1b[{number}~"),
    }
    .into_bytes()
}

fn function(number: u8, modifiers: Modifiers) -> Option<Vec<u8>> {
    let code = match number {
        1..=4 => {
            let last = char::from(b'P' + number - 1);
            let bytes = match parameter(modifiers) {
                Some(parameter) => format!("\x1b[1;{parameter}{last}"),
                None => format!("\x1bO{last}"),
            };
            return Some(bytes.into_bytes());
        }
        // A numeração do VT220 tem lacunas.
        5 => 15,
        6..=10 => number + 11,
        11..=14 => number + 12,
        15..=16 => number + 13,
        17..=20 => number + 14,
        _ => return None,
    };
    Some(numbered(code, modifiers))
}
