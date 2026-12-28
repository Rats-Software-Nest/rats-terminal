//! Clipboard do terminal hospedeiro por meio de OSC 52.

use crossterm::{clipboard::CopyToClipboard, execute};
use rats_runtime::ClipboardBackend;
use std::io::Write;

/// Envia a cópia ao terminal, que decide se a aceita. OSC 52 não confirma.
pub(super) struct Osc52<W>(pub(super) W);

impl<W: Write> ClipboardBackend for Osc52<W> {
    /// A resposta do terminal chegaria misturada à entrada, e a maioria dos
    /// terminais bloqueia a leitura por segurança.
    fn read(&mut self) -> Result<String, String> {
        Err("use o atalho de colagem do emulador de terminal".into())
    }

    fn write(&mut self, text: &str) -> Result<(), String> {
        execute!(self.0, CopyToClipboard::to_clipboard_from(text)).map_err(|err| err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    struct Broken;

    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::other("saída fechada"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn reports_write_failures_and_unsupported_reads() {
        assert_eq!(Osc52(Broken).write("x"), Err("saída fechada".into()));
        assert!(Osc52(Vec::new()).read().is_err());
    }
}
