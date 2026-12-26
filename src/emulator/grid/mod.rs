//! Tela do terminal: células, estilos, cursor e as operações sobre eles.
//!
//! [`Screen`] guarda só o que está visível. Quem a altera é
//! [`vt::interpret`](super::vt::interpret), a partir dos eventos do parser. A
//! grade não conhece sequências de escape nem o pseudoterminal.
//!
//! ```
//! use rats_terminal::emulator::{TerminalSize, grid::Screen, vt};
//!
//! let mut screen = Screen::new(TerminalSize::new(20, 2).unwrap())?;
//! let mut parser = vt::Parser::new();
//! parser.advance("\x1b[1mOlá\x1b[m, 世界".as_bytes(), |event| {
//!     vt::interpret(&mut screen, event);
//! });
//!
//! assert_eq!(screen.rows()[0].text(), "Olá, 世界");
//! assert!(screen.rows()[0].cells()[0].style().bold);
//! assert_eq!(screen.cursor().column, 9);
//! # Ok::<(), rats_terminal::emulator::TerminalError>(())
//! ```

mod cell;
mod cursor;
mod row;
mod screen;
mod style;

pub use cell::{Cell, CellWidth};
pub use cursor::Cursor;
pub use row::Row;
pub use screen::Screen;
pub(super) use screen::{Direction, Extent};
pub use style::{Color, Style, Underline};
