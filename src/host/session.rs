//! Ciclo de vida da sessão no terminal hospedeiro.

use super::{
    diagnostics::{RESTORATION, SESSION, error_kind, next_session_id},
    restoration::restore,
};
use crossterm::{cursor, event as ct, execute, terminal as ct_terminal};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::{
    io::{self, IsTerminal, Stdout},
    time::Instant,
};

/// Terminal em tela alternativa. Use uma única sessão por processo.
pub struct Session {
    terminal: Terminal<CrosstermBackend<Stdout>>,
    active: bool,
    id: u64,
    opened: Instant,
}

impl Session {
    pub fn open() -> io::Result<Self> {
        let started = Instant::now();
        let id = next_session_id();
        let mut out = io::stdout();
        if !out.is_terminal() || !io::stdin().is_terminal() {
            let err = io::Error::new(
                io::ErrorKind::NotConnected,
                "terminal interativo necessário",
            );
            tracing::warn!(
                target: SESSION,
                event = "host.session.rejected",
                component = "session",
                session_id = id,
                error_kind = error_kind(&err),
                recoverable = true,
                "stdin ou stdout não é um terminal interativo"
            );
            return Err(err);
        }
        if let Err(err) = ct_terminal::enable_raw_mode() {
            log_open_failure(id, "raw_mode", &err);
            return Err(err);
        }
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
            Ok(terminal) => {
                // A sessão existe antes do registro, então o Drop restaura o
                // terminal mesmo que o coletor entre em pânico.
                let session = Self {
                    terminal,
                    active: true,
                    id,
                    opened: Instant::now(),
                };
                tracing::info!(
                    target: SESSION,
                    event = "host.session.ready",
                    component = "session",
                    session_id = id,
                    duration_ms = started.elapsed().as_millis() as u64,
                    "sessão do terminal aberta"
                );
                Ok(session)
            }
            Err(err) => {
                let restored = restore();
                log_open_failure(id, "setup", &err);
                if let Err(err) = restored {
                    log_restoration_failure(id, &err);
                }
                Err(err)
            }
        }
    }

    pub fn terminal(&mut self) -> &mut Terminal<CrosstermBackend<Stdout>> {
        &mut self.terminal
    }

    pub fn close(mut self) -> io::Result<()> {
        if let Err(err) = restore() {
            tracing::warn!(
                target: RESTORATION,
                event = "host.restoration.retrying",
                component = "restoration",
                session_id = self.id,
                error_kind = error_kind(&err),
                error_code = err.raw_os_error(),
                recoverable = true,
                "falha ao restaurar o terminal; nova tentativa ao descartar a sessão"
            );
            return Err(err);
        }
        self.active = false;
        self.log_closed("close");
        Ok(())
    }

    pub(super) fn id(&self) -> u64 {
        self.id
    }

    fn log_closed(&self, reason: &'static str) {
        tracing::info!(
            target: SESSION,
            event = "host.session.closed",
            component = "session",
            session_id = self.id,
            reason,
            duration_ms = self.opened.elapsed().as_millis() as u64,
            "sessão do terminal encerrada"
        );
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.active {
            // Restaura antes de registrar: a limpeza não depende do coletor.
            match restore() {
                Ok(()) if std::thread::panicking() => self.log_closed("unwind"),
                Ok(()) => self.log_closed("drop"),
                Err(err) => log_restoration_failure(self.id, &err),
            }
        }
    }
}

fn log_open_failure(id: u64, stage: &'static str, err: &io::Error) {
    tracing::error!(
        target: SESSION,
        event = "host.session.open_failed",
        component = "session",
        session_id = id,
        stage,
        error_kind = error_kind(err),
        error_code = err.raw_os_error(),
        recoverable = true,
        "falha ao preparar o terminal"
    );
}

fn log_restoration_failure(id: u64, err: &io::Error) {
    tracing::error!(
        target: RESTORATION,
        event = "host.restoration.failed",
        component = "restoration",
        session_id = id,
        error_kind = error_kind(err),
        error_code = err.raw_os_error(),
        recoverable = false,
        "terminal pode ter ficado em modo raw ou na tela alternativa"
    );
}
