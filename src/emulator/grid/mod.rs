//! Tela do terminal: células, estilos, cursor, modos e as operações sobre eles.
//!
//! [`Screen`] guarda o que está visível e, se pedido, um histórico limitado. Quem a altera é
//! [`vt::interpret`](super::vt::interpret), a partir dos eventos do parser. A
//! grade não conhece sequências de escape nem o pseudoterminal.
//!
//! ```
//! use rats_terminal::emulator::{TerminalSize, grid::Screen, vt};
//!
//! let mut screen = Screen::new(TerminalSize::new(20, 2).unwrap())?;
//! let mut parser = vt::Parser::new();
//! let mut replies = Vec::new();
//! parser.advance("\x1b[1mOlá\x1b[m, 世界".as_bytes(), |event| {
//!     vt::interpret(&mut screen, event, &mut replies);
//! });
//!
//! assert_eq!(screen.rows()[0].text(), "Olá, 世界");
//! assert!(screen.rows()[0].cells()[0].style().bold);
//! assert_eq!(screen.cursor().column, 9);
//! # Ok::<(), rats_terminal::emulator::TerminalError>(())
//! ```

mod anchor;
mod cell;
mod charset;
mod cursor;
mod modes;
mod reflow;
mod row;
mod screen;
mod scrollback;
mod search;
mod selection;
mod style;

pub(super) use anchor::Place;
pub use cell::{Cell, CellWidth};
pub(super) use charset::Charset;
pub use cursor::{Cursor, CursorShape};
pub use modes::{Modes, MouseTracking};
pub(super) use reflow::rewrap;
pub use row::Row;
use row::Wrap;
pub use screen::Screen;
pub(super) use screen::{Direction, Extent};
pub use search::Query;
pub use selection::{Position, SelectionMode, TextRange};
pub use style::{Color, Style, Underline};
