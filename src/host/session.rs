//! Ciclo de vida da sessão no terminal hospedeiro.

use super::restoration::restore;
use crossterm::{cursor, event as ct, execute, terminal as ct_terminal};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::io::{self, IsTerminal, Stdout};

/// Terminal em tela alternativa. Use uma única sessão por processo.
pub struct Session {
    terminal: Terminal<CrosstermBackend<Stdout>>,
    active: bool,
}

impl Session {
    pub fn open() -> io::Result<Self> {
        let mut out = io::stdout();
        if !out.is_terminal() || !io::stdin().is_terminal() {
            return Err(io::Error::new(
                io::ErrorKind::NotConnected,
                "terminal interativo necessário",
            ));
        }
        ct_terminal::enable_raw_mode()?;
        let terminal = execute!(
            out,
            ct_terminal::EnterAlternateScreen,
            cursor::Hide,
            ct::EnableMouseCapture,
            ct::EnableFocusChange,
            ct::EnableBracketedPaste
        )
        .and_then(|()| Terminal::new(CrosstermBackend::new(out)));
        match terminal {
            Ok(terminal) => Ok(Self {
                terminal,
                active: true,
            }),
            Err(err) => {
                let _ = restore();
                Err(err)
            }
        }
    }

    pub fn terminal(&mut self) -> &mut Terminal<CrosstermBackend<Stdout>> {
        &mut self.terminal
    }

    pub fn close(mut self) -> io::Result<()> {
        restore()?;
        self.active = false;
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.active {
            let _ = restore();
        }
    }
}
