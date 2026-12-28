//! O parser não pode entrar em pânico, e o resultado não pode depender de onde
//! a entrada é dividida. O primeiro byte escolhe o tamanho das partes.
#![no_main]

use libfuzzer_sys::fuzz_target;
use rats_terminal::emulator::vt::{Discarded, Event, Parser};

/// Eventos como texto. Texto e dados contíguos são reunidos.
fn parse<'a>(chunks: impl Iterator<Item = &'a [u8]>) -> (Vec<(u8, Vec<u8>)>, Discarded) {
    let mut parser = Parser::new();
    let mut events: Vec<(u8, Vec<u8>)> = Vec::new();
    for chunk in chunks {
        parser.advance(chunk, |event| {
            let (kind, data) = match event {
                Event::Text(text) => {
                    assert!(!text.is_empty() && !text.contains(char::is_control));
                    (0, text.as_bytes().to_vec())
                }
                Event::DcsData(data) => (1, data.to_vec()),
                event => (2, format!("{event:?}").into_bytes()),
            };
            match events.last_mut() {
                Some((last, all)) if *last == kind && kind < 2 => all.extend(data),
                _ => events.push((kind, data)),
            }
        });
    }
    (events, parser.discarded())
}

fuzz_target!(|data: &[u8]| {
    let Some((&size, bytes)) = data.split_first() else {
        return;
    };
    let size = usize::from(size) + 1;
    assert_eq!(parse(bytes.chunks(size)), parse(std::iter::once(bytes)));
});
