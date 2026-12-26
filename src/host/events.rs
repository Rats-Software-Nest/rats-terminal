//! Leitura de eventos Crossterm e conversão para os tipos do rats-input.

use crossterm::event as ct;
use rats_input::{Button, Chord, Event, Key, KeyState, Modifiers, Mouse};
use std::{io, time::Duration};

fn modifiers(value: ct::KeyModifiers) -> Modifiers {
    use ct::KeyModifiers as M;
    Modifiers {
        shift: value.contains(M::SHIFT),
        control: value.contains(M::CONTROL),
        alt: value.contains(M::ALT),
        super_key: value.contains(M::SUPER),
    }
}

fn button(value: ct::MouseButton) -> Button {
    match value {
        ct::MouseButton::Left => Button::Left,
        ct::MouseButton::Right => Button::Right,
        ct::MouseButton::Middle => Button::Middle,
    }
}

/// Converte eventos suportados para o contrato independente do terminal.
pub fn normalize(event: ct::Event) -> Option<Event> {
    Some(match event {
        ct::Event::Key(event) => {
            use ct::KeyCode as C;
            let mut mods = modifiers(event.modifiers);
            let key = match event.code {
                C::Char(ch) => Key::Char(ch.to_ascii_lowercase()),
                C::Esc => Key::Escape,
                C::Enter => Key::Enter,
                C::Tab => Key::Tab,
                C::BackTab => {
                    mods.shift = true;
                    Key::Tab
                }
                C::Backspace => Key::Backspace,
                C::Delete => Key::Delete,
                C::Insert => Key::Insert,
                C::Up => Key::Up,
                C::Down => Key::Down,
                C::Left => Key::Left,
                C::Right => Key::Right,
                C::Home => Key::Home,
                C::End => Key::End,
                C::PageUp => Key::PageUp,
                C::PageDown => Key::PageDown,
                C::F(number) => Key::Function(number),
                _ => return None,
            };
            let state = match event.kind {
                ct::KeyEventKind::Press => KeyState::Press,
                ct::KeyEventKind::Repeat => KeyState::Repeat,
                ct::KeyEventKind::Release => KeyState::Release,
            };
            Event::Key(
                Chord {
                    key,
                    modifiers: mods,
                },
                state,
            )
        }
        ct::Event::Mouse(event) => {
            use ct::MouseEventKind as M;
            let action = match event.kind {
                M::Down(value) => Mouse::Press(button(value)),
                M::Up(value) => Mouse::Release(button(value)),
                M::Drag(value) => Mouse::Drag(button(value)),
                M::Moved => Mouse::Move,
                M::ScrollUp => Mouse::Scroll {
                    horizontal: 0,
                    vertical: 1,
                },
                M::ScrollDown => Mouse::Scroll {
                    horizontal: 0,
                    vertical: -1,
                },
                M::ScrollLeft => Mouse::Scroll {
                    horizontal: -1,
                    vertical: 0,
                },
                M::ScrollRight => Mouse::Scroll {
                    horizontal: 1,
                    vertical: 0,
                },
            };
            Event::Mouse {
                action,
                column: event.column,
                row: event.row,
                modifiers: modifiers(event.modifiers),
            }
        }
        ct::Event::Resize(columns, rows) => Event::Resize { columns, rows },
        ct::Event::FocusGained => Event::Focus(true),
        ct::Event::FocusLost => Event::Focus(false),
        ct::Event::Paste(value) => Event::Paste(value),
    })
}

pub fn poll(timeout: Duration) -> io::Result<Option<Event>> {
    Ok(poll_input(timeout)?.map(|input| input.event))
}

/// Um gesto do terminal: o evento normalizado e o texto que ele confirma.
pub(super) struct Input {
    pub(super) event: Event,
    pub(super) text: Option<Event>,
}

pub(super) fn poll_input(timeout: Duration) -> io::Result<Option<Input>> {
    if !ct::poll(timeout)? {
        return Ok(None);
    }
    let raw = ct::read()?;
    let text = committed_text(&raw, cfg!(windows)).map(|ch| Event::Text(ch.into()));
    Ok(normalize(raw).map(|event| Input { event, text }))
}

/// Caractere digitado, com a caixa original. Atalhos não confirmam texto.
///
/// No Windows, AltGr chega como Control+Alt (`altgr`). A combinação confirma
/// texto quando o caractere não é letra ASCII nem dígito, porque nesses casos
/// o Crossterm devolve o caractere base de um atalho.
fn committed_text(event: &ct::Event, altgr: bool) -> Option<char> {
    let ct::Event::Key(event) = event else {
        return None;
    };
    let ct::KeyCode::Char(ch) = event.code else {
        return None;
    };
    let mods = modifiers(event.modifiers);
    let shortcut = match (mods.control, mods.alt) {
        (false, false) => false,
        (true, true) => !altgr || ch.is_ascii_alphanumeric(),
        _ => true,
    };
    (event.kind != ct::KeyEventKind::Release && !shortcut && !mods.super_key && !ch.is_control())
        .then_some(ch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(
        ch: char,
        mods: ct::KeyModifiers,
        kind: ct::KeyEventKind,
        altgr: bool,
    ) -> Option<char> {
        let event = ct::KeyEvent::new_with_kind(ct::KeyCode::Char(ch), mods, kind);
        committed_text(&ct::Event::Key(event), altgr)
    }

    #[test]
    fn commits_typed_characters_and_filters_shortcuts() {
        use ct::{KeyEventKind as Kind, KeyModifiers as Mods};
        for ch in ['a', 'A', 'Ç', 'ã', '界', '🦀', ' ', '/'] {
            for kind in [Kind::Press, Kind::Repeat] {
                assert_eq!(typed(ch, Mods::NONE, kind, false), Some(ch));
                assert_eq!(typed(ch, Mods::SHIFT, kind, false), Some(ch));
            }
            assert_eq!(typed(ch, Mods::NONE, Kind::Release, false), None);
            for mods in [Mods::CONTROL, Mods::ALT, Mods::SUPER] {
                assert_eq!(typed(ch, mods, Kind::Press, true), None);
            }
        }
        assert_eq!(typed('\u{7f}', Mods::NONE, Kind::Press, false), None);
        let enter = ct::KeyEvent::new(ct::KeyCode::Enter, Mods::NONE);
        assert_eq!(committed_text(&ct::Event::Key(enter), false), None);
        assert_eq!(committed_text(&ct::Event::Paste("a".into()), false), None);
    }

    #[test]
    fn altgr_commits_symbols_but_not_control_alt_shortcuts() {
        use ct::{KeyEventKind as Kind, KeyModifiers as Mods};
        let altgr = Mods::CONTROL | Mods::ALT;
        for ch in ['/', '@', '€', 'ą'] {
            assert_eq!(typed(ch, altgr, Kind::Press, true), Some(ch));
            assert_eq!(typed(ch, altgr, Kind::Press, false), None);
        }
        for ch in ['a', 'Q', '7'] {
            assert_eq!(typed(ch, altgr, Kind::Press, true), None);
        }
    }

    #[test]
    fn normalizes_backtab() {
        let raw = ct::KeyEvent::new(ct::KeyCode::BackTab, ct::KeyModifiers::NONE);
        assert_eq!(
            normalize(ct::Event::Key(raw)),
            Some(Event::Key(
                Chord {
                    key: Key::Tab,
                    modifiers: Modifiers {
                        shift: true,
                        ..Modifiers::default()
                    }
                },
                KeyState::Press
            ))
        );
    }
}
