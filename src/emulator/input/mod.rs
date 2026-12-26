//! Tradução de teclado, mouse, colagem e foco para os bytes que um programa de
//! terminal espera.
//!
//! [`encode`] recebe os eventos do rats-input e os modos da
//! [`Screen`](super::grid::Screen). O resultado deve ser escrito no
//! pseudoterminal.
//!
//! ```
//! use rats_input::Event;
//! use rats_terminal::emulator::{grid::Modes, input::encode};
//!
//! let modes = Modes::default();
//! assert_eq!(encode(&Event::Text("ls".into()), &modes).unwrap(), b"ls");
//! assert_eq!(encode(&Event::Paste("a\nb".into()), &modes).unwrap(), b"a\rb");
//! assert_eq!(encode(&Event::Focus(true), &modes), None);
//! ```

mod keyboard;
mod mouse;
mod paste;

use rats_input::{Event, KeyState};

use super::grid::Modes;

/// Bytes a enviar ao programa, ou `None` se o evento não lhe diz respeito.
///
/// O texto digitado vem de [`Event::Text`]. Um [`Event::Key`] com um caractere
/// só produz bytes com Control ou Alt, para que um gesto que gera os dois eventos
/// não escreva duas vezes. Combinações com a tecla Super ficam para a aplicação.
///
/// As coordenadas do mouse são células da tela emulada, a partir de zero. Uma
/// aplicação que guarde o mouse para si, como na seleção de texto, não deve
/// passar esses eventos.
pub fn encode(event: &Event, modes: &Modes) -> Option<Vec<u8>> {
    let bytes = match event {
        Event::Key(_, KeyState::Release) => return None,
        Event::Key(chord, _) => keyboard::encode(*chord, modes)?,
        // Enter, Tab e semelhantes chegam como teclas.
        Event::Text(text) => text
            .chars()
            .filter(|ch| !ch.is_control())
            .collect::<String>()
            .into_bytes(),
        Event::Paste(text) => paste::encode(text, modes),
        Event::Mouse {
            action,
            column,
            row,
            modifiers,
        } => mouse::encode(*action, (*column, *row), *modifiers, modes)?,
        Event::Focus(focused) if modes.focus => {
            if *focused {
                b"\x1b[I".to_vec()
            } else {
                b"\x1b[O".to_vec()
            }
        }
        _ => return None,
    };
    (!bytes.is_empty()).then_some(bytes)
}
