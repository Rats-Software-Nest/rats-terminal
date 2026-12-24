//! Reversão do estado do terminal hospedeiro.

use crossterm::{cursor, event as ct, execute, terminal as ct_terminal};
use std::io;

/// Tenta todas as etapas, mesmo que uma falhe, e devolve o primeiro erro.
pub(super) fn restore() -> io::Result<()> {
    let mut out = io::stdout();
    let results = [
        execute!(
            out,
            ct::DisableBracketedPaste,
            ct::DisableFocusChange,
            ct::DisableMouseCapture,
            cursor::Show,
            ct_terminal::LeaveAlternateScreen
        ),
        ct_terminal::disable_raw_mode(),
    ];
    results.into_iter().collect()
}
