//! Sessão Crossterm com restauração e eventos normalizados.

use crossterm::{cursor, event as ct, execute, terminal as ct_terminal};
use ratatui::{Terminal, backend::CrosstermBackend};
use rats_input::{Button, Chord, Event, Key, KeyState, Modifiers, Mouse};
use rats_runtime::{Runtime, View};
use std::{
    io::{self, IsTerminal, Stdout},
    time::{Duration, Instant},
};

/// Terminal em tela alternativa. Use uma única sessão por processo.
pub struct Session {
    terminal: Terminal<CrosstermBackend<Stdout>>,
    active: bool,
}

fn restore() -> io::Result<()> {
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

/// Indicação conservadora de suporte a cores de 24 bits pelo ambiente.
pub fn truecolor() -> bool {
    matches!(
        std::env::var("COLORTERM").as_deref(),
        Ok("truecolor" | "24bit")
    )
}

fn modifiers(value: ct::KeyModifiers) -> Modifiers {
    use ct::KeyModifiers as M;
    Modifiers {
        shift: value.contains(M::SHIFT),
        control: value.contains(M::CONTROL),
        alt: value.contains(M::ALT),
        super_key: value.contains(M::SUPER),
    }
}

fn button(value: ct::MouseButton) -> Button {
    match value {
        ct::MouseButton::Left => Button::Left,
        ct::MouseButton::Right => Button::Right,
        ct::MouseButton::Middle => Button::Middle,
    }
}

/// Converte eventos suportados para o contrato independente do terminal.
pub fn normalize(event: ct::Event) -> Option<Event> {
    Some(match event {
        ct::Event::Key(event) => {
            use ct::KeyCode as C;
            let mut mods = modifiers(event.modifiers);
            let key = match event.code {
                C::Char(ch) => Key::Char(ch.to_ascii_lowercase()),
                C::Esc => Key::Escape,
                C::Enter => Key::Enter,
                C::Tab => Key::Tab,
                C::BackTab => {
                    mods.shift = true;
                    Key::Tab
                }
                C::Backspace => Key::Backspace,
                C::Delete => Key::Delete,
                C::Insert => Key::Insert,
                C::Up => Key::Up,
                C::Down => Key::Down,
                C::Left => Key::Left,
                C::Right => Key::Right,
                C::Home => Key::Home,
                C::End => Key::End,
                C::PageUp => Key::PageUp,
                C::PageDown => Key::PageDown,
                C::F(number) => Key::Function(number),
                _ => return None,
            };
            let state = match event.kind {
                ct::KeyEventKind::Press => KeyState::Press,
                ct::KeyEventKind::Repeat => KeyState::Repeat,
                ct::KeyEventKind::Release => KeyState::Release,
            };
            Event::Key(
                Chord {
                    key,
                    modifiers: mods,
                },
                state,
            )
        }
        ct::Event::Mouse(event) => {
            use ct::MouseEventKind as M;
            let action = match event.kind {
                M::Down(value) => Mouse::Press(button(value)),
                M::Up(value) => Mouse::Release(button(value)),
                M::Drag(value) => Mouse::Drag(button(value)),
                M::Moved => Mouse::Move,
                M::ScrollUp => Mouse::Scroll {
                    horizontal: 0,
                    vertical: 1,
                },
                M::ScrollDown => Mouse::Scroll {
                    horizontal: 0,
                    vertical: -1,
                },
                M::ScrollLeft => Mouse::Scroll {
                    horizontal: -1,
                    vertical: 0,
                },
                M::ScrollRight => Mouse::Scroll {
                    horizontal: 1,
                    vertical: 0,
                },
            };
            Event::Mouse {
                action,
                column: event.column,
                row: event.row,
                modifiers: modifiers(event.modifiers),
            }
        }
        ct::Event::Resize(columns, rows) => Event::Resize { columns, rows },
        ct::Event::FocusGained => Event::Focus(true),
        ct::Event::FocusLost => Event::Focus(false),
        ct::Event::Paste(value) => Event::Paste(value),
    })
}

pub fn poll(timeout: Duration) -> io::Result<Option<Event>> {
    if ct::poll(timeout)? {
        Ok(normalize(ct::read()?))
    } else {
        Ok(None)
    }
}

/// Preserva o caractere original do terminal, independentemente da tecla normalizada.
fn committed_text(event: &ct::Event) -> Option<Event> {
    let ct::Event::Key(event) = event else {
        return None;
    };
    let ct::KeyCode::Char(ch) = event.code else {
        return None;
    };
    let mods = modifiers(event.modifiers);
    (event.kind != ct::KeyEventKind::Release
        && !mods.control
        && !mods.alt
        && !mods.super_key
        && !ch.is_control())
    .then(|| Event::Text(ch.to_string()))
}

/// Executa a mesma aplicação Ratatui em um terminal interativo.
pub fn run<A: View<M>, M>(mut runtime: Runtime<A, M>) -> io::Result<()> {
    let mut session = Session::open()?;
    while !runtime.exiting() {
        runtime.advance(Instant::now());
        if let Some(request) = runtime.take_clipboard_request() {
            let result = match request {
                rats_runtime::Clipboard::Write(text) => execute!(
                    session.terminal().backend_mut(),
                    crossterm::clipboard::CopyToClipboard::to_clipboard_from(text)
                ),
                rats_runtime::Clipboard::Read => Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "use o atalho de colagem do emulador de terminal",
                )),
            };
            if let Err(err) = result {
                runtime.dispatch(rats_runtime::Event::Input(Event::ClipboardError(
                    err.to_string(),
                )));
            }
        }
        runtime.draw(session.terminal())?;
        if runtime.exiting() {
            break;
        }
        if ct::poll(runtime.wait_time())? {
            let event = ct::read()?;
            let text = committed_text(&event);
            if let Some(event) = normalize(event) {
                if matches!(event, Event::Resize { .. }) {
                    runtime.invalidate();
                }
                runtime.dispatch(rats_runtime::Event::Input(event));
            }
            if let Some(text) = text {
                runtime.dispatch(rats_runtime::Event::Input(text));
            }
        }
    }
    session.close()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_capitalization_and_filters_control_shortcuts() {
        let ev = |ch, mods| ct::Event::Key(ct::KeyEvent::new(ct::KeyCode::Char(ch), mods));
        assert_eq!(
            committed_text(&ev('A', ct::KeyModifiers::SHIFT)),
            Some(Event::Text("A".into()))
        );
        assert_eq!(committed_text(&ev('a', ct::KeyModifiers::CONTROL)), None);
    }

    #[test]
    fn normalizes_backtab() {
        let raw = ct::KeyEvent::new(ct::KeyCode::BackTab, ct::KeyModifiers::NONE);
        assert_eq!(
            normalize(ct::Event::Key(raw)),
            Some(Event::Key(
                Chord {
                    key: Key::Tab,
                    modifiers: Modifiers {
                        shift: true,
                        ..Modifiers::default()
                    }
                },
                KeyState::Press
            ))
        );
    }
}
