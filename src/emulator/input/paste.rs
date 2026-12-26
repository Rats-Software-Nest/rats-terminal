//! Texto colado.

use crate::emulator::grid::Modes;

/// Caracteres de controle são retirados: um deles poderia encerrar a colagem
/// delimitada e fazer o resto passar por comando digitado.
pub(super) fn encode(text: &str, modes: &Modes) -> Vec<u8> {
    let clean: String = text
        .chars()
        .filter(|ch| !ch.is_control() || matches!(ch, '\t' | '\n' | '\r'))
        .collect();
    if modes.bracketed_paste {
        format!("\x1b[200~{clean}\x1b[201~").into_bytes()
    } else {
        // Sem delimitação, cada linha é como se fosse digitada.
        clean.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
    }
}
