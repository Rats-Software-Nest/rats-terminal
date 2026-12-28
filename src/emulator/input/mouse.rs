//! Mouse nos formatos original e SGR do xterm.

use rats_input::{Button, Modifiers, Mouse};

use super::keyboard;
use crate::emulator::grid::{Modes, MouseTracking};

/// Linhas que cada passo da roda anda quando vira setas.
const SCROLL_LINES: usize = 3;
/// Último valor que o formato original representa.
const LAST_COORDINATE: u16 = 222;

pub(super) fn encode(
    action: Mouse,
    position: (u16, u16),
    modifiers: Modifiers,
    modes: &Modes,
) -> Option<Vec<u8>> {
    if modes.mouse == MouseTracking::Off {
        return scroll_as_arrows(action, modes);
    }
    let dragging = matches!(modes.mouse, MouseTracking::Drag | MouseTracking::Motion);
    match action {
        Mouse::Press(button) => report(code(button), false, position, modifiers, modes),
        Mouse::Release(button) => report(code(button), true, position, modifiers, modes),
        Mouse::Drag(button) if dragging => {
            report(code(button) + 32, false, position, modifiers, modes)
        }
        Mouse::Move if modes.mouse == MouseTracking::Motion => {
            report(35, false, position, modifiers, modes)
        }
        Mouse::Drag(_) | Mouse::Move => None,
        Mouse::Scroll {
            horizontal,
            vertical,
        } => {
            let mut bytes = Vec::new();
            for (steps, forward, backward) in [(vertical, 64, 65), (horizontal, 67, 66)] {
                let button = if steps > 0 { forward } else { backward };
                let step = report(button, false, position, modifiers, modes)?;
                bytes.extend(step.repeat(steps.unsigned_abs().into()));
            }
            Some(bytes)
        }
    }
}

fn code(button: Button) -> u8 {
    match button {
        Button::Left => 0,
        Button::Middle => 1,
        Button::Right => 2,
    }
}

fn report(
    button: u8,
    release: bool,
    (column, row): (u16, u16),
    modifiers: Modifiers,
    modes: &Modes,
) -> Option<Vec<u8>> {
    let modifiers = u8::from(modifiers.shift) << 2
        | u8::from(modifiers.alt) << 3
        | u8::from(modifiers.control) << 4;
    if modes.mouse_sgr {
        let button = button + modifiers;
        let last = if release { 'm' } else { 'M' };
        let (column, row) = (u32::from(column) + 1, u32::from(row) + 1);
        return Some(format!("\x1b[<{button};{column};{row}{last}").into_bytes());
    }
    // O formato original não diz qual botão foi solto.
    let button = if release { 3 } else { button } + modifiers;
    let coordinate = |value: u16| {
        let value = u8::try_from(value).ok()?;
        (u16::from(value) <= LAST_COORDINATE).then(|| value + 33)
    };
    Some(vec![
        0x1b,
        b'[',
        b'M',
        button + 32,
        coordinate(column)?,
        coordinate(row)?,
    ])
}

fn scroll_as_arrows(action: Mouse, modes: &Modes) -> Option<Vec<u8>> {
    let Mouse::Scroll { vertical, .. } = action else {
        return None;
    };
    if !modes.alternate_screen || !modes.alternate_scroll {
        return None;
    }
    let last = if vertical > 0 { 'A' } else { 'B' };
    let arrow = keyboard::cursor(last, Modifiers::default(), modes);
    Some(arrow.repeat(usize::from(vertical.unsigned_abs()) * SCROLL_LINES))
}
