//! Máquina de estados, baseada no diagrama de Paul Williams para o VT500 com
//! a entrada em UTF-8. <https://vt100.net/emu/dec_ansi_parser>

use super::{
    super::diagnostics::VT,
    sequence::{Event, Header, Rejected},
};

const CAN: u8 = 0x18;
const SUB: u8 = 0x1a;
const ESC: u8 = 0x1b;
const BEL: u8 = 0x07;
const DEL: u8 = 0x7f;

/// Tamanho máximo de uma sequência OSC, em bytes. As maiores são descartadas.
pub const OSC_LIMIT: usize = 64 * 1024;

/// Quantidades do que o parser descartou desde a criação.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Discarded {
    /// Sequências fora da gramática ou interrompidas por outra.
    pub malformed: u64,
    /// Sequências que passaram de algum limite.
    pub oversized: u64,
    /// Trechos de UTF-8 inválido trocados por U+FFFD.
    pub invalid_utf8: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Ground,
    Escape,
    Csi,
    Osc,
    DcsHeader,
    DcsData,
    /// SOS, PM, APC e strings rejeitadas, sem evento. BEL só encerra OSC.
    IgnoredString {
        bell_ends: bool,
    },
    /// ESC dentro de uma string: só `\` a termina.
    StringEscape(StringKind),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StringKind {
    Osc,
    Dcs,
    Ignored,
}

/// Parser incremental. Guarda o estado entre as chamadas de
/// [`Parser::advance`].
#[derive(Debug)]
pub struct Parser {
    state: State,
    header: Header,
    /// O cabeçalho atual já foi recusado. O parser só procura o fim dele.
    rejected: bool,
    osc: Vec<u8>,
    /// Início de um caractere UTF-8 cortado no fim da entrada anterior.
    partial: [u8; 4],
    partial_len: usize,
    discarded: Discarded,
}

impl Default for Parser {
    fn default() -> Self {
        Self::new()
    }
}

impl Parser {
    pub const fn new() -> Self {
        Self {
            state: State::Ground,
            header: Header::new(),
            rejected: false,
            osc: Vec::new(),
            partial: [0; 4],
            partial_len: 0,
            discarded: Discarded {
                malformed: 0,
                oversized: 0,
                invalid_utf8: 0,
            },
        }
    }

    /// Processa os bytes na ordem e chama `emit` para cada evento.
    pub fn advance(&mut self, mut bytes: &[u8], mut emit: impl FnMut(Event<'_>)) {
        while let Some(&byte) = bytes.first() {
            // Zero indica que o mesmo byte continua no novo estado.
            let used = match self.state {
                State::Ground => self.ground(bytes, &mut emit),
                State::Escape => self.escape(byte, &mut emit),
                State::Csi | State::DcsHeader => self.header(byte, &mut emit),
                State::Osc => self.osc(bytes, &mut emit),
                State::DcsData => self.dcs_data(bytes, &mut emit),
                State::IgnoredString { bell_ends } => {
                    self.ignored_string(bell_ends, bytes, &mut emit)
                }
                State::StringEscape(kind) => self.string_escape(kind, byte, &mut emit),
            };
            bytes = &bytes[used..];
        }
    }

    /// Totais do que foi descartado.
    pub fn discarded(&self) -> Discarded {
        self.discarded
    }

    fn ground(&mut self, bytes: &[u8], emit: &mut impl FnMut(Event<'_>)) -> usize {
        if self.partial_len > 0 {
            return self.complete_character(bytes[0], emit);
        }
        let end = bytes
            .iter()
            .position(|&byte| byte < 0x20 || byte == DEL)
            .unwrap_or(bytes.len());
        if end > 0 {
            self.text(&bytes[..end], end == bytes.len(), emit);
            return end;
        }
        match bytes[0] {
            ESC => self.enter_escape(),
            DEL => {}
            control => emit(Event::Control(control)),
        }
        1
    }

    /// Emite uma sequência de bytes sem controles C0. No fim da entrada, um
    /// caractere incompleto fica guardado.
    fn text(&mut self, mut bytes: &[u8], at_end: bool, emit: &mut impl FnMut(Event<'_>)) {
        loop {
            let error = match std::str::from_utf8(bytes) {
                Ok(text) => return emit_text(text, emit),
                Err(error) => error,
            };
            let (valid, rest) = bytes.split_at(error.valid_up_to());
            if let Ok(text) = std::str::from_utf8(valid) {
                emit_text(text, emit);
            }
            match error.error_len() {
                None if at_end => {
                    self.partial[..rest.len()].copy_from_slice(rest);
                    self.partial_len = rest.len();
                    return;
                }
                None => return self.replace_invalid(emit),
                Some(len) => {
                    self.replace_invalid(emit);
                    bytes = &rest[len..];
                }
            }
        }
    }

    fn complete_character(&mut self, byte: u8, emit: &mut impl FnMut(Event<'_>)) -> usize {
        self.partial[self.partial_len] = byte;
        let len = self.partial_len + 1;
        let partial = self.partial;
        match std::str::from_utf8(&partial[..len]) {
            Ok(text) => {
                self.partial_len = 0;
                emit_text(text, emit);
                1
            }
            Err(error) if error.error_len().is_none() => {
                self.partial_len = len;
                1
            }
            // O byte não continua o caractere, e pode iniciar outra coisa.
            Err(_) => {
                self.partial_len = 0;
                self.replace_invalid(emit);
                0
            }
        }
    }

    fn replace_invalid(&mut self, emit: &mut impl FnMut(Event<'_>)) {
        self.discarded.invalid_utf8 += 1;
        emit(Event::Text("\u{fffd}"));
    }

    fn enter_escape(&mut self) {
        self.header.clear();
        self.rejected = false;
        self.state = State::Escape;
    }

    fn escape(&mut self, byte: u8, emit: &mut impl FnMut(Event<'_>)) -> usize {
        if let Some(used) = self.interrupt(byte, emit) {
            return used;
        }
        let introducer = !self.header.has_intermediates();
        match byte {
            0x20..=0x2f => {
                let result = self.header.intermediate(byte);
                self.check(result);
            }
            b'[' if introducer => self.state = State::Csi,
            b'P' if introducer => self.state = State::DcsHeader,
            b']' if introducer => {
                self.osc.clear();
                self.state = State::Osc;
            }
            b'X' | b'^' | b'_' if introducer => {
                self.state = State::IgnoredString { bell_ends: false };
            }
            _ => {
                self.state = State::Ground;
                if !self.rejected {
                    emit(Event::Escape(self.header.finish(byte)));
                }
            }
        }
        1
    }

    fn header(&mut self, byte: u8, emit: &mut impl FnMut(Event<'_>)) -> usize {
        if let Some(used) = self.interrupt(byte, emit) {
            return used;
        }
        if byte >= 0x40 {
            let sequence = self.header.finish(byte);
            self.state = match (self.state, self.rejected) {
                (State::DcsHeader, true) => State::IgnoredString { bell_ends: false },
                (State::DcsHeader, false) => {
                    emit(Event::DcsStart(sequence));
                    State::DcsData
                }
                (_, true) => State::Ground,
                (_, false) => {
                    emit(Event::Csi(sequence));
                    State::Ground
                }
            };
        } else if !self.rejected {
            let result = match byte {
                0x20..=0x2f => self.header.intermediate(byte),
                b'0'..=b';' => self.header.parameter(byte),
                _ => self.header.mark_private(byte),
            };
            self.check(result);
        }
        1
    }

    /// Trata os bytes que não pertencem à gramática das sequências. `None` se o
    /// byte pertence.
    fn interrupt(&mut self, byte: u8, emit: &mut impl FnMut(Event<'_>)) -> Option<usize> {
        match byte {
            ESC => {
                self.discarded.malformed += 1;
                self.enter_escape();
            }
            CAN | SUB => {
                self.state = State::Ground;
                emit(Event::Control(byte));
            }
            // Controles no meio de uma sequência valem na hora, menos em DCS.
            0..=0x1f if self.state != State::DcsHeader => emit(Event::Control(byte)),
            0..=0x1f | DEL => {}
            // Só ASCII forma sequências. O byte volta a ser lido como texto.
            0x80.. => {
                self.discarded.malformed += 1;
                self.state = State::Ground;
                return Some(0);
            }
            _ => return None,
        }
        Some(1)
    }

    fn check(&mut self, result: Result<(), Rejected>) {
        if self.rejected {
            return;
        }
        match result {
            Ok(()) => return,
            Err(Rejected::Malformed) => self.discarded.malformed += 1,
            Err(Rejected::Oversized) => self.count_oversized("header"),
        }
        self.rejected = true;
    }

    fn osc(&mut self, bytes: &[u8], emit: &mut impl FnMut(Event<'_>)) -> usize {
        let end = bytes
            .iter()
            .position(|&byte| byte < 0x20)
            .unwrap_or(bytes.len());
        if self.osc.len() + end > OSC_LIMIT {
            self.count_oversized("osc");
            self.state = State::IgnoredString { bell_ends: true };
            return end;
        }
        self.osc.extend_from_slice(&bytes[..end]);
        let Some(&control) = bytes.get(end) else {
            return end;
        };
        match control {
            BEL => {
                self.state = State::Ground;
                emit(Event::Osc(&self.osc));
            }
            _ => self.string_control(control, StringKind::Osc, emit),
        }
        end + 1
    }

    fn dcs_data(&mut self, bytes: &[u8], emit: &mut impl FnMut(Event<'_>)) -> usize {
        let end = bytes
            .iter()
            .position(|byte| matches!(*byte, CAN | SUB | ESC))
            .unwrap_or(bytes.len());
        if end > 0 {
            emit(Event::DcsData(&bytes[..end]));
            return end;
        }
        self.string_control(bytes[0], StringKind::Dcs, emit);
        1
    }

    fn ignored_string(
        &mut self,
        bell_ends: bool,
        bytes: &[u8],
        emit: &mut impl FnMut(Event<'_>),
    ) -> usize {
        let end = bytes
            .iter()
            .position(|&byte| matches!(byte, CAN | SUB | ESC) || (bell_ends && byte == BEL));
        let Some(end) = end else {
            return bytes.len();
        };
        match bytes[end] {
            BEL => self.state = State::Ground,
            control => self.string_control(control, StringKind::Ignored, emit),
        }
        end + 1
    }

    /// Controle dentro de uma string. Os que não a encerram são ignorados.
    fn string_control(&mut self, byte: u8, kind: StringKind, emit: &mut impl FnMut(Event<'_>)) {
        match byte {
            ESC => self.state = State::StringEscape(kind),
            CAN | SUB => {
                self.state = State::Ground;
                if kind == StringKind::Dcs {
                    emit(Event::DcsEnd { complete: false });
                }
                emit(Event::Control(byte));
            }
            _ => {}
        }
    }

    fn string_escape(
        &mut self,
        kind: StringKind,
        byte: u8,
        emit: &mut impl FnMut(Event<'_>),
    ) -> usize {
        let complete = byte == b'\\';
        match kind {
            StringKind::Osc if complete => emit(Event::Osc(&self.osc)),
            StringKind::Dcs => emit(Event::DcsEnd { complete }),
            _ => {}
        }
        if complete {
            self.state = State::Ground;
            return 1;
        }
        self.discarded.malformed += 1;
        self.enter_escape();
        0
    }

    fn count_oversized(&mut self, limit: &'static str) {
        if self.discarded.oversized == 0 {
            // Só a primeira vez: a entrada controla a frequência.
            tracing::warn!(
                target: VT,
                event = "emulator.vt.limit_exceeded",
                component = "vt",
                limit,
                recoverable = true,
                "sequência descartada por passar do limite; as próximas só entram na contagem"
            );
        }
        self.discarded.oversized += 1;
    }
}

/// Emite o texto, separando os controles C1 codificados em UTF-8.
fn emit_text(mut text: &str, emit: &mut impl FnMut(Event<'_>)) {
    while let Some(start) = text.find(|ch| matches!(ch, '\u{80}'..='\u{9f}')) {
        if start > 0 {
            emit(Event::Text(&text[..start]));
        }
        emit(Event::Control(text.as_bytes()[start + 1]));
        text = &text[start + 2..];
    }
    if !text.is_empty() {
        emit(Event::Text(text));
    }
}
