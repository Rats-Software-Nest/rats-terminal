//! Significado das sequências: traduz cada evento em operações da tela.

use super::{Event, Params, Sequence};
use crate::emulator::grid::{
    Charset, Color, CursorShape, Direction, Extent, MouseTracking, Screen, Style, Underline,
};

/// Aplica um evento à tela e acrescenta a `replies` o que o programa perguntou.
/// As respostas devem ser escritas no pseudoterminal, na ordem, junto com a
/// entrada do usuário.
///
/// O que a tela ainda não representa é ignorado, como títulos, links e perguntas
/// sobre as cores do tema.
pub fn interpret(screen: &mut Screen, event: Event<'_>, replies: &mut Vec<u8>) {
    let returned = matches!(event, Event::Control(b'\r'));
    match event {
        Event::Text(text) => screen.print(text),
        Event::Control(byte) => control(screen, byte),
        Event::Escape(sequence) => escape(screen, sequence, replies),
        Event::Csi(sequence) => match (sequence.private, sequence.intermediates) {
            (None, []) => csi(screen, sequence, replies),
            (Some(b'?'), []) => private_csi(screen, sequence, replies),
            (private, intermediates) => {
                extended_csi(screen, private, intermediates, sequence, replies);
            }
        },
        Event::Osc(_) | Event::DcsStart(_) | Event::DcsData(_) | Event::DcsEnd { .. } => {}
    }
    screen.set_returned(returned);
}

fn control(screen: &mut Screen, byte: u8) {
    match byte {
        0x08 => screen.move_left(1),
        b'\t' => screen.tab(1),
        b'\n' | 0x0b | 0x0c => {
            screen.finish_line_break();
            if screen.modes().newline {
                screen.set_column(0);
            }
            screen.index();
        }
        b'\r' => screen.set_column(0),
        0x0e => screen.shift_charset(1),
        0x0f => screen.shift_charset(0),
        _ => {}
    }
}

fn escape(screen: &mut Screen, sequence: Sequence<'_>, replies: &mut Vec<u8>) {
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
        ([], b'Z') => replies.extend(PRIMARY_ATTRIBUTES),
        ([], b'c') => screen.reset(),
        ([b'#'], b'8') => screen.fill_alignment(),
        ([slot @ (b'(' | b')')], name) => {
            let charset = match name {
                b'0' => Charset::Drawing,
                b'A' => Charset::British,
                b'B' => Charset::Ascii,
                _ => return,
            };
            screen.set_charset(usize::from(*slot == b')'), charset);
        }
        _ => {}
    }
}

/// VT220 com cores ANSI.
const PRIMARY_ATTRIBUTES: &[u8] = b"\x1b[?62;22c";

fn numbers(sequence: Sequence<'_>) -> impl Iterator<Item = u16> {
    sequence.params.iter().map(|group| group[0])
}

/// Sequências iniciadas por `CSI ?`.
fn private_csi(screen: &mut Screen, sequence: Sequence<'_>, replies: &mut Vec<u8>) {
    match sequence.final_byte {
        final_byte @ (b'h' | b'l') => {
            for mode in numbers(sequence) {
                set_private_mode(screen, mode, final_byte == b'h');
            }
        }
        b'n' if numbers(sequence).next() == Some(6) => {
            let (row, column) = screen.reported_position();
            replies.extend(format!("\x1b[?{row};{column}R").bytes());
        }
        _ => {}
    }
}

/// Sequências CSI com outros marcadores ou com bytes intermediários.
fn extended_csi(
    screen: &mut Screen,
    private: Option<u8>,
    intermediates: &[u8],
    sequence: Sequence<'_>,
    replies: &mut Vec<u8>,
) {
    let first = numbers(sequence).next().unwrap_or(0);
    match (private, intermediates, sequence.final_byte) {
        (None, b"!", b'p') => screen.soft_reset(),
        (None, b" ", b'q') => {
            let shape = match first {
                0 => CursorShape::Default,
                1 | 2 => CursorShape::Block,
                3 | 4 => CursorShape::Underline,
                5 | 6 => CursorShape::Bar,
                _ => return,
            };
            screen.set_cursor_shape(shape);
            screen.set_cursor_blinking((first != 0).then_some(first % 2 == 1));
        }
        (None | Some(b'?'), b"$", b'p') => {
            let (mark, state) = if private.is_some() {
                ("?", private_mode(screen, first))
            } else {
                ("", ansi_mode(screen, first))
            };
            let state = match state {
                None => 0,
                Some(true) => 1,
                Some(false) => 2,
            };
            replies.extend(format!("\x1b[{mark}{first};{state}$y").bytes());
        }
        (Some(b'>'), [], b'c') if first == 0 => {
            replies.extend(format!("\x1b[>0;{};0c", version_number()).bytes());
        }
        (Some(b'>'), [], b'q') if first == 0 => {
            let version = env!("CARGO_PKG_VERSION");
            replies.extend(format!("\x1bP>|rats-terminal({version})\x1b\\").bytes());
        }
        _ => {}
    }
}

/// Versão do crate como um número só: 1.2.3 vira 10203.
fn version_number() -> u32 {
    env!("CARGO_PKG_VERSION")
        .split(['.', '-', '+'])
        .take(3)
        .fold(0, |number, part| {
            number * 100 + part.parse::<u32>().unwrap_or(0)
        })
}

fn set_ansi_mode(screen: &mut Screen, mode: u16, on: bool) {
    match mode {
        4 => screen.set_insert(on),
        20 => screen.modes_mut().newline = on,
        _ => {}
    }
}

/// Estado de um modo, ou `None` se ele não é conhecido.
fn ansi_mode(screen: &Screen, mode: u16) -> Option<bool> {
    match mode {
        4 => Some(screen.insert()),
        20 => Some(screen.modes().newline),
        _ => None,
    }
}

fn set_private_mode(screen: &mut Screen, mode: u16, on: bool) {
    let mouse = |tracking| if on { tracking } else { MouseTracking::Off };
    match mode {
        1 => screen.modes_mut().application_cursor = on,
        5 => screen.modes_mut().reverse_video = on,
        6 => screen.set_origin(on),
        7 => screen.set_autowrap(on),
        12 => screen.set_cursor_blinking(Some(on)),
        25 => screen.set_cursor_visible(on),
        47 | 1047 => {
            if on {
                screen.enter_alternate();
            } else {
                screen.leave_alternate();
            }
        }
        1000 => screen.modes_mut().mouse = mouse(MouseTracking::Buttons),
        1002 => screen.modes_mut().mouse = mouse(MouseTracking::Drag),
        1003 => screen.modes_mut().mouse = mouse(MouseTracking::Motion),
        1004 => screen.modes_mut().focus = on,
        1006 => screen.modes_mut().mouse_sgr = on,
        1007 => screen.modes_mut().alternate_scroll = on,
        1048 => {
            if on {
                screen.save_cursor();
            } else {
                screen.restore_cursor();
            }
        }
        1049 => {
            if !on {
                if screen.leave_alternate() {
                    screen.restore_cursor();
                }
            } else if !screen.modes().alternate_screen {
                screen.save_cursor();
                screen.enter_alternate();
            }
        }
        2004 => screen.modes_mut().bracketed_paste = on,
        _ => {}
    }
}

/// Estado de um modo privado, ou `None` se ele não é conhecido.
fn private_mode(screen: &Screen, mode: u16) -> Option<bool> {
    let modes = screen.modes();
    Some(match mode {
        1 => modes.application_cursor,
        5 => modes.reverse_video,
        6 => screen.origin(),
        7 => screen.autowrap(),
        12 => screen.cursor().blinking == Some(true),
        25 => screen.cursor().visible,
        47 | 1047 | 1049 => modes.alternate_screen,
        1000 => modes.mouse == MouseTracking::Buttons,
        1002 => modes.mouse == MouseTracking::Drag,
        1003 => modes.mouse == MouseTracking::Motion,
        1004 => modes.focus,
        1006 => modes.mouse_sgr,
        1007 => modes.alternate_scroll,
        2004 => modes.bracketed_paste,
        _ => return None,
    })
}

/// Sequências CSI sem marcador nem bytes intermediários.
fn csi(screen: &mut Screen, sequence: Sequence<'_>, replies: &mut Vec<u8>) {
    let mut values = numbers(sequence).map(usize::from);
    match sequence.final_byte {
        b'm' => return select_style(screen.style_mut(), sequence.params),
        final_byte @ (b'h' | b'l') => {
            for mode in numbers(sequence) {
                set_ansi_mode(screen, mode, final_byte == b'h');
            }
            return;
        }
        _ => {}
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
        b'J' if first == 3 => screen.clear_history(),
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
        b'c' if first == 0 => replies.extend(PRIMARY_ATTRIBUTES),
        b'd' => screen.set_row(position),
        b'g' => match first {
            0 => screen.clear_tab(),
            3 => screen.clear_all_tabs(),
            _ => {}
        },
        b'n' => match first {
            5 => replies.extend(b"\x1b[0n"),
            6 => {
                let (row, column) = screen.reported_position();
                replies.extend(format!("\x1b[{row};{column}R").bytes());
            }
            _ => {}
        },
        b'r' => {
            // Sem a última linha, a região vai até o fim da tela.
            let bottom = second.checked_sub(1).unwrap_or(usize::MAX);
            screen.set_region(position, bottom);
        }
        b's' => screen.save_cursor(),
        // Das operações de janela, só a pergunta pelo tamanho em células.
        b't' if first == 18 => {
            let (rows, columns) = (screen.rows().len(), screen.columns());
            replies.extend(format!("\x1b[8;{rows};{columns}t").bytes());
        }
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
