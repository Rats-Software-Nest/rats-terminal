use crossterm::event as ct;
use crossterm::event::{
    KeyCode as Code, KeyEventKind as Kind, KeyModifiers as Mods, MouseEventKind,
};
use rats_input::{Button, Chord, Event, Key, KeyState, Modifiers, Mouse};
use rats_terminal::normalize;

fn key(code: Code, modifiers: Mods, kind: Kind) -> Option<Event> {
    normalize(ct::Event::Key(ct::KeyEvent::new_with_kind(
        code, modifiers, kind,
    )))
}

#[test]
fn folds_ascii_case_but_preserves_unicode() {
    for (raw, expected) in [
        ('A', 'a'),
        ('a', 'a'),
        ('7', '7'),
        ('?', '?'),
        ('Á', 'Á'),
        ('á', 'á'),
        ('界', '界'),
        ('🦀', '🦀'),
    ] {
        assert_eq!(
            key(Code::Char(raw), Mods::NONE, Kind::Press),
            Some(Event::Key(
                Chord {
                    key: Key::Char(expected),
                    modifiers: Modifiers::default()
                },
                KeyState::Press,
            )),
            "caractere de entrada {raw:?}"
        );
    }
}

#[test]
fn preserves_supported_modifiers_and_each_key_state() {
    for (raw, expected) in [
        (
            Mods::SHIFT,
            Modifiers {
                shift: true,
                ..Modifiers::default()
            },
        ),
        (
            Mods::CONTROL,
            Modifiers {
                control: true,
                ..Modifiers::default()
            },
        ),
        (
            Mods::ALT,
            Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        ),
        (
            Mods::SUPER,
            Modifiers {
                super_key: true,
                ..Modifiers::default()
            },
        ),
        (Mods::HYPER | Mods::META, Modifiers::default()),
    ] {
        for (kind, state) in [
            (Kind::Press, KeyState::Press),
            (Kind::Repeat, KeyState::Repeat),
            (Kind::Release, KeyState::Release),
        ] {
            assert_eq!(
                key(Code::Char('A'), raw, kind),
                Some(Event::Key(
                    Chord {
                        key: Key::Char('a'),
                        modifiers: expected
                    },
                    state
                )),
                "{raw:?}, {kind:?}"
            );
        }
    }
}

#[test]
fn maps_special_keys_and_preserves_existing_backtab_modifiers() {
    for (raw, expected) in [
        (Code::Esc, Key::Escape),
        (Code::Enter, Key::Enter),
        (Code::Tab, Key::Tab),
        (Code::Backspace, Key::Backspace),
        (Code::Delete, Key::Delete),
        (Code::Insert, Key::Insert),
        (Code::Up, Key::Up),
        (Code::Down, Key::Down),
        (Code::Left, Key::Left),
        (Code::Right, Key::Right),
        (Code::Home, Key::Home),
        (Code::End, Key::End),
        (Code::PageUp, Key::PageUp),
        (Code::PageDown, Key::PageDown),
        (Code::F(1), Key::Function(1)),
        (Code::F(12), Key::Function(12)),
    ] {
        assert_eq!(
            key(raw, Mods::NONE, Kind::Press),
            Some(Event::Key(
                Chord {
                    key: expected,
                    modifiers: Modifiers::default()
                },
                KeyState::Press,
            )),
            "{raw:?}"
        );
    }
    assert_eq!(
        key(Code::BackTab, Mods::ALT | Mods::CONTROL, Kind::Repeat),
        Some(Event::Key(
            Chord {
                key: Key::Tab,
                modifiers: Modifiers {
                    shift: true,
                    alt: true,
                    control: true,
                    super_key: false
                },
            },
            KeyState::Repeat,
        ))
    );
}

#[test]
fn drops_unsupported_keys() {
    for code in [Code::Null, Code::CapsLock, Code::Pause, Code::Menu] {
        assert_eq!(key(code, Mods::NONE, Kind::Press), None, "{code:?}");
    }
}

fn assert_mouse(raw: MouseEventKind, action: Mouse, column: u16, row: u16) {
    assert_eq!(
        normalize(ct::Event::Mouse(ct::MouseEvent {
            kind: raw,
            column,
            row,
            modifiers: Mods::SHIFT | Mods::ALT | Mods::CONTROL | Mods::SUPER,
        })),
        Some(Event::Mouse {
            action,
            column,
            row,
            modifiers: Modifiers {
                shift: true,
                alt: true,
                control: true,
                super_key: true
            },
        }),
        "{raw:?}"
    );
}

#[test]
fn normalizes_press_release_and_drag_for_each_mouse_button() {
    for (raw, button) in [
        (ct::MouseButton::Left, Button::Left),
        (ct::MouseButton::Right, Button::Right),
        (ct::MouseButton::Middle, Button::Middle),
    ] {
        assert_mouse(MouseEventKind::Down(raw), Mouse::Press(button), 0, 0);
        assert_mouse(MouseEventKind::Up(raw), Mouse::Release(button), 27, 3);
        assert_mouse(MouseEventKind::Drag(raw), Mouse::Drag(button), 2, u16::MAX);
    }
}

#[test]
fn normalizes_mouse_movement_and_scroll_on_both_axes() {
    for (raw, action) in [
        (MouseEventKind::Moved, Mouse::Move),
        (
            MouseEventKind::ScrollUp,
            Mouse::Scroll {
                horizontal: 0,
                vertical: 1,
            },
        ),
        (
            MouseEventKind::ScrollDown,
            Mouse::Scroll {
                horizontal: 0,
                vertical: -1,
            },
        ),
        (
            MouseEventKind::ScrollLeft,
            Mouse::Scroll {
                horizontal: -1,
                vertical: 0,
            },
        ),
        (
            MouseEventKind::ScrollRight,
            Mouse::Scroll {
                horizontal: 1,
                vertical: 0,
            },
        ),
    ] {
        assert_mouse(raw, action, 38, 12);
    }
}

#[test]
fn preserves_focus_paste_and_resize() {
    let text = "Á 🦀\nsegunda linha\t";
    for (raw, expected) in [
        (ct::Event::FocusGained, Event::Focus(true)),
        (ct::Event::FocusLost, Event::Focus(false)),
        (ct::Event::Paste(text.into()), Event::Paste(text.into())),
        (ct::Event::Paste(String::new()), Event::Paste(String::new())),
        (
            ct::Event::Resize(123, 35),
            Event::Resize {
                columns: 123,
                rows: 35,
            },
        ),
        (
            ct::Event::Resize(0, 0),
            Event::Resize {
                columns: 0,
                rows: 0,
            },
        ),
    ] {
        assert_eq!(normalize(raw), Some(expected));
    }
}
