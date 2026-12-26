//! Leitura do que um programa escreve no terminal.
//!
//! [`Parser`] recebe os bytes que um programa escreve e produz [`Event`]s, sem
//! saber o que eles significam. [`interpret`] aplica cada evento a uma
//! [`Screen`](super::grid::Screen). O parser não depende do pseudoterminal e aceita bytes de qualquer
//! origem, divididos em qualquer ponto.
//!
//! O conteúdo não é confiável: nenhuma entrada causa pânico, e a memória usada
//! por uma sequência tem limite.
//!
//! ```
//! use rats_terminal::emulator::vt::{Event, Parser};
//!
//! let mut parser = Parser::new();
//! let mut text = String::new();
//! for chunk in [&b"ol\xc3"[..], b"\xa1 \x1b[1", b"mrats"] {
//!     parser.advance(chunk, |event| match event {
//!         Event::Text(value) => text.push_str(value),
//!         Event::Csi(sequence) => {
//!             assert_eq!(sequence.final_byte, b'm');
//!             assert!(sequence.params.iter().eq([&[1][..]]));
//!         }
//!         _ => {}
//!     });
//! }
//! assert_eq!(text, "olá rats");
//! ```

mod interpreter;
mod parser;
mod sequence;

pub use interpreter::interpret;
pub use parser::{Discarded, OSC_LIMIT, Parser};
pub use sequence::{Event, Params, Sequence};
