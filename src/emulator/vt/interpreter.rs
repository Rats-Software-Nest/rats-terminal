//! Significado das sequências: traduz cada evento em operações da tela.

use super::{Event, Params, Sequence};
use crate::emulator::grid::{Color, Direction, Extent, Screen, Style, Underline};

/// Aplica um evento à tela. O que ela ainda não representa é ignorado, como
/// títulos, tela alternativa e pedidos de resposta.
pub fn interpret(screen: &mut Screen, event: Event<'_>) {
    match event {
        Event::Text(text) => screen.print(text),
        Event::Control(byte) => control(screen, byte),
        Event::Escape(sequence) => escape(screen, sequence),
        Event::Csi(sequence) => csi(screen, sequence),
        Event::Osc(_) | Event::DcsStart(_) | Event::DcsData(_) | Event::DcsEnd { .. } => {}
    }
}

fn control(screen: &mut Screen, byte: u8) {
    match byte {
        0x08 => screen.move_left(1),
        b'\t' => screen.tab(1),
        b'\n' | 0x0b | 0x0c => {
            screen.index();
        }
        b'\r' => screen.set_column(0),
        _ => {}
    }
}

fn escape(screen: &mut Screen, sequence: Sequence<'_>) {
    match (sequence.intermediates, sequence.final_byte) {
        ([], b'7') => screen.save_cursor(),
        ([], b'8') => screen.restore_cursor(),
        ([], b'D') => {
            screen.index();
        }
        ([], b'E') => {
            screen.set_column(0);
            screen.index();
        }
        ([], b'H') => screen.set_tab(),
        ([], b'M') => screen.reverse_index(),
        ([], b'c') => screen.reset(),
        ([b'#'], b'8') => screen.fill_alignment(),
        _ => {}
    }
}

fn csi(screen: &mut Screen, sequence: Sequence<'_>) {
    if !sequence.intermediates.is_empty() {
        return;
    }
    let mut values = sequence.params.iter().map(|group| usize::from(group[0]));
    match (sequence.private, sequence.final_byte) {
        (None, b'm') => return select_style(screen.style_mut(), sequence.params),
        (None, final_byte @ (b'h' | b'l')) => {
            for mode in values {
                if mode == 4 {
                    screen.set_insert(final_byte == b'h');
                }
            }
            return;
        }
        (Some(b'?'), final_byte @ (b'h' | b'l')) => {
            let enable = final_byte == b'h';
            for mode in values {
                match mode {
                    6 => screen.set_origin(enable),
                    7 => screen.set_autowrap(enable),
                    25 => screen.set_cursor_visible(enable),
                    _ => {}
                }
            }
            return;
        }
        (Some(_), _) => return,
        (None, _) => {}
    }

    let first = values.next().unwrap_or(0);
    let second = values.next().unwrap_or(0);
    // Quantidades e posições começam em um, e zero vale um.
    let count = first.max(1);
    let position = count - 1;
    match sequence.final_byte {
        b'@' => screen.insert_characters(count),
        b'A' => screen.move_rows(Direction::Up, count),
        b'B' | b'e' => screen.move_rows(Direction::Down, count),
        b'C' | b'a' => screen.move_right(count),
        b'D' => screen.move_left(count),
        b'E' => {
            screen.move_rows(Direction::Down, count);
            screen.set_column(0);
        }
        b'F' => {
            screen.move_rows(Direction::Up, count);
            screen.set_column(0);
        }
        b'G' | b'`' => screen.set_column(position),
        b'H' | b'f' => {
            screen.set_row(position);
            screen.set_column(second.max(1) - 1);
        }
        b'I' => screen.tab(count),
        b'J' => {
            if let Some(extent) = extent(first) {
                screen.erase_screen(extent);
            }
        }
        b'K' => {
            if let Some(extent) = extent(first) {
                screen.erase_line(extent);
            }
        }
        b'L' => screen.shift_lines(Direction::Down, count),
        b'M' => screen.shift_lines(Direction::Up, count),
        b'P' => screen.delete_characters(count),
        b'S' => screen.scroll(Direction::Up, count),
        b'T' => screen.scroll(Direction::Down, count),
        b'X' => screen.erase_characters(count),
        b'Z' => screen.back_tab(count),
        b'b' => screen.repeat(count),
        b'd' => screen.set_row(position),
        b'g' => match first {
            0 => screen.clear_tab(),
            3 => screen.clear_all_tabs(),
            _ => {}
        },
        b'r' => {
            // Sem a última linha, a região vai até o fim da tela.
            let bottom = second.checked_sub(1).unwrap_or(usize::MAX);
            screen.set_region(position, bottom);
        }
        b's' => screen.save_cursor(),
        b'u' => screen.restore_cursor(),
        _ => {}
    }
}

fn extent(parameter: usize) -> Option<Extent> {
    match parameter {
        0 => Some(Extent::ToEnd),
        1 => Some(Extent::ToStart),
        2 => Some(Extent::All),
        _ => None,
    }
}

/// SGR. Atributos desconhecidos são ignorados sem afetar os seguintes.
fn select_style(style: &mut Style, params: &Params) {
    let mut groups = params.iter();
    let Some(mut group) = groups.next() else {
        *style = Style::default();
        return;
    };
    loop {
        match group[0] {
            0 => *style = Style::default(),
            1 => style.bold = true,
            2 => style.faint = true,
            3 => style.italic = true,
            4 => {
                style.underline = match group.get(1) {
                    None | Some(1) => Underline::Single,
                    Some(0) => Underline::None,
                    Some(2) => Underline::Double,
                    Some(3) => Underline::Curly,
                    Some(4) => Underline::Dotted,
                    Some(5) => Underline::Dashed,
                    Some(_) => style.underline,
                };
            }
            5 | 6 => style.blink = true,
            7 => style.inverse = true,
            8 => style.hidden = true,
            9 => style.strikethrough = true,
            21 => style.underline = Underline::Double,
            22 => {
                style.bold = false;
                style.faint = false;
            }
            23 => style.italic = false,
            24 => style.underline = Underline::None,
            25 => style.blink = false,
            27 => style.inverse = false,
            28 => style.hidden = false,
            29 => style.strikethrough = false,
            value @ 30..=37 => style.foreground = indexed(value - 30),
            39 => style.foreground = Color::Default,
            value @ 40..=47 => style.background = indexed(value - 40),
            49 => style.background = Color::Default,
            53 => style.overline = true,
            55 => style.overline = false,
            59 => style.underline_color = Color::Default,
            value @ 90..=97 => style.foreground = indexed(value - 90 + 8),
            value @ 100..=107 => style.background = indexed(value - 100 + 8),
            target @ (38 | 48 | 58) => {
                let color = if group.len() > 1 {
                    color_from_group(&group[1..])
                } else {
                    color_from_sequence(&mut groups)
                };
                if let Some(color) = color {
                    match target {
                        38 => style.foreground = color,
                        48 => style.background = color,
                        _ => style.underline_color = color,
                    }
                }
            }
            _ => {}
        }
        match groups.next() {
            Some(next) => group = next,
            None => return,
        }
    }
}

fn indexed(value: u16) -> Color {
    // Quem chama só passa valores de 0 a 15.
    Color::Indexed(value as u8)
}

fn component(value: u16) -> Option<u8> {
    value.try_into().ok()
}

/// Cor com `:`, como `38:2::R:G:B`. O espaço de cores pode ser omitido.
fn color_from_group(values: &[u16]) -> Option<Color> {
    match *values {
        [5, index, ..] => Some(Color::Indexed(component(index)?)),
        [2, r, g, b] | [2, _, r, g, b, ..] => {
            Some(Color::Rgb(component(r)?, component(g)?, component(b)?))
        }
        _ => None,
    }
}

/// Cor com `;`, como `38;2;R;G;B`, que consome os parâmetros seguintes.
fn color_from_sequence<'a>(groups: &mut impl Iterator<Item = &'a [u16]>) -> Option<Color> {
    let mut next = || groups.next().map(|group| group[0]);
    match next()? {
        5 => Some(Color::Indexed(component(next()?)?)),
        2 => {
            let (r, g, b) = (next()?, next()?, next()?);
            Some(Color::Rgb(component(r)?, component(g)?, component(b)?))
        }
        _ => None,
    }
}
