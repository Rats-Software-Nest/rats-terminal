//! Bytes enviados ao programa para cada evento de entrada.

use rats_input::{Button, Chord, Event, Key, KeyState, Modifiers, Mouse};
use rats_terminal::emulator::{
    TerminalSize,
    grid::{Modes, Screen},
    input::encode,
    vt::{Parser, interpret},
};

/// Modos ligados pelas sequências que um programa usaria.
fn modes(sequences: &str) -> Modes {
    let mut screen = Screen::new(TerminalSize::new(80, 24).unwrap()).unwrap();
    Parser::new().advance(sequences.as_bytes(), |event| {
        interpret(&mut screen, event, &mut Vec::new());
    });
    *screen.modes()
}

fn show(bytes: Option<Vec<u8>>) -> String {
    bytes.map_or("nada".into(), |bytes| bytes.escape_ascii().to_string())
}

const NONE: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: false,
    super_key: false,
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    ..NONE
};
const CONTROL: Modifiers = Modifiers {
    control: true,
    ..NONE
};
const ALT: Modifiers = Modifiers { alt: true, ..NONE };

fn key_event(key: Key, modifiers: Modifiers, state: KeyState) -> Event {
    Event::Key(Chord { key, modifiers }, state)
}

fn key(key: Key, modifiers: Modifiers) -> String {
    let event = key_event(key, modifiers, KeyState::Press);
    show(encode(&event, &Modes::default()))
}

#[test]
fn text_comes_only_from_text_events() {
    let text = |text: &str| encode(&Event::Text(text.into()), &Modes::default());
    assert_eq!(text("Ç世").unwrap(), "Ç世".as_bytes());
    // Enter chega como tecla. Repetido no texto, valeria por dois.
    assert_eq!(text("\r"), None);
    assert_eq!(text(""), None);
    assert_eq!(key(Key::Char('a'), NONE), "nada");
    assert_eq!(key(Key::Char('a'), SHIFT), "nada");
}

#[test]
fn control_and_alt_combine_with_characters() {
    for (ch, expected) in [
        ('a', "\\x01"),
        ('z', "\\x1a"),
        (' ', "\\x00"),
        ('@', "\\x00"),
        ('2', "\\x00"),
        ('[', "\\x1b"),
        ('3', "\\x1b"),
        ('\\', "\\x1c"),
        (']', "\\x1d"),
        ('^', "\\x1e"),
        ('_', "\\x1f"),
        ('/', "\\x1f"),
        ('7', "\\x1f"),
        ('8', "\\x7f"),
        ('?', "\\x7f"),
        ('1', "1"),
    ] {
        assert_eq!(key(Key::Char(ch), CONTROL), expected, "{ch}");
    }
    assert_eq!(key(Key::Char('b'), ALT), "\\x1bb");
    let both = |a: Modifiers, b: Modifiers| Modifiers {
        shift: a.shift || b.shift,
        control: a.control || b.control,
        alt: a.alt || b.alt,
        super_key: false,
    };
    assert_eq!(key(Key::Char('b'), both(ALT, SHIFT)), "\\x1bB");
    assert_eq!(key(Key::Char('b'), both(ALT, CONTROL)), "\\x1b\\x02");
    assert_eq!(key(Key::Char('é'), ALT), "\\x1b\\xc3\\xa9");
}

#[test]
fn special_keys_follow_xterm() {
    for (name, plain, shifted) in [
        (Key::Up, "\\x1b[A", "\\x1b[1;2A"),
        (Key::Down, "\\x1b[B", "\\x1b[1;2B"),
        (Key::Right, "\\x1b[C", "\\x1b[1;2C"),
        (Key::Left, "\\x1b[D", "\\x1b[1;2D"),
        (Key::Home, "\\x1b[H", "\\x1b[1;2H"),
        (Key::End, "\\x1b[F", "\\x1b[1;2F"),
        (Key::Insert, "\\x1b[2~", "\\x1b[2;2~"),
        (Key::Delete, "\\x1b[3~", "\\x1b[3;2~"),
        (Key::PageUp, "\\x1b[5~", "\\x1b[5;2~"),
        (Key::PageDown, "\\x1b[6~", "\\x1b[6;2~"),
        (Key::Function(1), "\\x1bOP", "\\x1b[1;2P"),
        (Key::Function(4), "\\x1bOS", "\\x1b[1;2S"),
        (Key::Function(5), "\\x1b[15~", "\\x1b[15;2~"),
        (Key::Function(6), "\\x1b[17~", "\\x1b[17;2~"),
        (Key::Function(10), "\\x1b[21~", "\\x1b[21;2~"),
        (Key::Function(11), "\\x1b[23~", "\\x1b[23;2~"),
        (Key::Function(12), "\\x1b[24~", "\\x1b[24;2~"),
        (Key::Function(14), "\\x1b[26~", "\\x1b[26;2~"),
        (Key::Function(15), "\\x1b[28~", "\\x1b[28;2~"),
        (Key::Function(17), "\\x1b[31~", "\\x1b[31;2~"),
        (Key::Function(20), "\\x1b[34~", "\\x1b[34;2~"),
        (Key::Function(21), "nada", "nada"),
        (Key::Function(0), "nada", "nada"),
        (Key::Enter, "\\r", "\\r"),
        (Key::Escape, "\\x1b", "\\x1b"),
        (Key::Tab, "\\t", "\\x1b[Z"),
        (Key::Backspace, "\\x7f", "\\x7f"),
    ] {
        assert_eq!(key(name, NONE), plain, "{name:?}");
        assert_eq!(key(name, SHIFT), shifted, "{name:?} com Shift");
    }
    assert_eq!(key(Key::Left, CONTROL), "\\x1b[1;5D");
    assert_eq!(key(Key::Left, ALT), "\\x1b[1;3D");
    assert_eq!(key(Key::Enter, ALT), "\\x1b\\r");
    assert_eq!(key(Key::Backspace, CONTROL), "\\x08");
    assert_eq!(key(Key::Backspace, ALT), "\\x1b\\x7f");
}

#[test]
fn modes_change_some_keys() {
    let key = |sequences, key, modifiers| {
        show(encode(
            &key_event(key, modifiers, KeyState::Repeat),
            &modes(sequences),
        ))
    };
    assert_eq!(key("\x1b[?1h", Key::Up, NONE), "\\x1bOA");
    assert_eq!(key("\x1b[?1h", Key::Home, NONE), "\\x1bOH");
    assert_eq!(key("\x1b[?1h", Key::Up, CONTROL), "\\x1b[1;5A");
    assert_eq!(key("\x1b[20h", Key::Enter, NONE), "\\r\\n");
}

#[test]
fn some_events_are_not_for_the_program() {
    let modes = modes("\x1b[?1003;1004;1006;2004h");
    let super_key = Modifiers {
        super_key: true,
        ..NONE
    };
    for event in [
        key_event(Key::Enter, NONE, KeyState::Release),
        key_event(Key::Up, super_key, KeyState::Press),
        key_event(Key::Char('c'), super_key, KeyState::Press),
        Event::Resize {
            columns: 1,
            rows: 1,
        },
        Event::Composition {
            text: "a".into(),
            cursor: None,
        },
        Event::Close,
    ] {
        assert_eq!(encode(&event, &modes), None, "{event:?}");
    }
}

#[test]
fn paste_cannot_leave_its_delimiters() {
    let paste = |text: &str, sequences| show(encode(&Event::Paste(text.into()), &modes(sequences)));
    assert_eq!(paste("a\r\nb\nc\td", ""), "a\\rb\\rc\\td");
    assert_eq!(paste("a\nb", "\x1b[?2004h"), "\\x1b[200~a\\nb\\x1b[201~");
    assert_eq!(
        paste("a\x1b[201~\x03\u{9b}rm", "\x1b[?2004h"),
        "\\x1b[200~a[201~rm\\x1b[201~"
    );
    assert_eq!(paste("a\x1b\x04b", ""), "ab");
}

#[test]
fn focus_is_reported_on_request() {
    let focus = |focused, sequences| show(encode(&Event::Focus(focused), &modes(sequences)));
    assert_eq!(focus(true, ""), "nada");
    assert_eq!(focus(true, "\x1b[?1004h"), "\\x1b[I");
    assert_eq!(focus(false, "\x1b[?1004h"), "\\x1b[O");
}

fn mouse_at(action: Mouse, column: u16, row: u16, modifiers: Modifiers, sequences: &str) -> String {
    let event = Event::Mouse {
        action,
        column,
        row,
        modifiers,
    };
    show(encode(&event, &modes(sequences)))
}

const LEFT: Mouse = Mouse::Press(Button::Left);

fn scroll(horizontal: i8, vertical: i8) -> Mouse {
    Mouse::Scroll {
        horizontal,
        vertical,
    }
}

#[test]
fn mouse_uses_the_requested_format() {
    let sgr = "\x1b[?1000;1006h";
    let mouse = |action, modifiers| mouse_at(action, 9, 4, modifiers, sgr);
    assert_eq!(mouse(LEFT, NONE), "\\x1b[<0;10;5M");
    assert_eq!(mouse(Mouse::Press(Button::Middle), NONE), "\\x1b[<1;10;5M");
    assert_eq!(mouse(Mouse::Release(Button::Right), NONE), "\\x1b[<2;10;5m");
    assert_eq!(mouse(LEFT, SHIFT), "\\x1b[<4;10;5M");
    assert_eq!(mouse(LEFT, ALT), "\\x1b[<8;10;5M");
    assert_eq!(mouse(LEFT, CONTROL), "\\x1b[<16;10;5M");
    assert_eq!(mouse(scroll(0, 1), NONE), "\\x1b[<64;10;5M");
    assert_eq!(mouse(scroll(0, -2), NONE), "\\x1b[<65;10;5M\\x1b[<65;10;5M");
    assert_eq!(mouse(scroll(-1, 0), NONE), "\\x1b[<66;10;5M");
    assert_eq!(mouse(scroll(1, 0), NONE), "\\x1b[<67;10;5M");
    assert_eq!(mouse(scroll(0, 0), NONE), "nada");
    assert_eq!(
        mouse_at(LEFT, 999, u16::MAX, NONE, sgr),
        "\\x1b[<0;1000;65536M"
    );

    let old = |action, column| mouse_at(action, column, 4, NONE, "\x1b[?1000h");
    assert_eq!(old(LEFT, 9), "\\x1b[M *%");
    assert_eq!(old(Mouse::Release(Button::Left), 9), "\\x1b[M#*%");
    // Além da coluna 223, o formato original não representa a posição.
    assert_eq!(old(LEFT, 222), "\\x1b[M \\xff%");
    assert_eq!(old(LEFT, 223), "nada");
    assert_eq!(old(LEFT, 300), "nada");
}

#[test]
fn mouse_movement_depends_on_the_tracking() {
    let mouse = |action, mode| mouse_at(action, 0, 0, NONE, &format!("\x1b[?{mode};1006h"));
    let drag = Mouse::Drag(Button::Left);
    assert_eq!(mouse(drag, 1000), "nada");
    assert_eq!(mouse(drag, 1002), "\\x1b[<32;1;1M");
    assert_eq!(mouse(drag, 1003), "\\x1b[<32;1;1M");
    assert_eq!(mouse(Mouse::Move, 1002), "nada");
    assert_eq!(mouse(Mouse::Move, 1003), "\\x1b[<35;1;1M");
    assert_eq!(mouse_at(LEFT, 0, 0, NONE, "\x1b[?1006h"), "nada");
}

#[test]
fn wheel_becomes_arrows_on_the_alternate_screen() {
    let wheel = |vertical, sequences| mouse_at(scroll(0, vertical), 0, 0, NONE, sequences);
    assert_eq!(wheel(1, ""), "nada");
    assert_eq!(wheel(1, "\x1b[?1049h"), "\\x1b[A".repeat(3));
    assert_eq!(wheel(-1, "\x1b[?1049;1h"), "\\x1bOB".repeat(3));
    assert_eq!(wheel(1, "\x1b[?1049h\x1b[?1007l"), "nada");
    assert_eq!(wheel(1, "\x1b[?1049;1000;1006h"), "\\x1b[<64;1;1M");
}
