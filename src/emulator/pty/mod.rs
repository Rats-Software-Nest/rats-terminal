//! Pseudoterminal: o canal de bytes entre o emulador e um programa.
//!
//! [`Pty::open`] cria as duas pontas. [`PtyPeer`] é a ponta do programa e é
//! entregue a [`Process::spawn`](super::process::Process::spawn). [`Pty`] fica
//! com o emulador. Leitura e escrita bloqueiam, então cada uma deve ficar na
//! sua thread: um programa pode parar de ler enquanto espera que leiam a saída
//! dele.
//!
//! ```
//! use rats_terminal::emulator::{TerminalSize, process::Process, pty::Pty};
//! use std::{
//!     io::{Read, Write},
//!     process::Command,
//! };
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let size = TerminalSize::new(80, 24).expect("tamanho não vazio");
//! let (mut pty, peer) = Pty::open(size)?;
//! let mut command = Command::new("/bin/sh");
//! command.args(["-c", "read nome; echo olá, $nome"]);
//! let mut process = Process::spawn(command, peer)?;
//!
//! let mut reader = pty.take_reader().expect("primeiro leitor");
//! pty.writer().write_all(b"rats\n")?;
//! let mut output = String::new();
//! reader.read_to_string(&mut output)?;
//! assert!(output.ends_with("olá, rats\r\n"));
//! assert!(process.wait()?.success());
//! # Ok(())
//! # }
//! ```

mod linux;

use super::{
    TerminalError, TerminalSize,
    diagnostics::{PTY, error_kind},
};
use linux::Master;
use std::{
    io::{self, Read, Write},
    os::fd::OwnedFd,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

/// Ponta do emulador. Descartar equivale a [`Pty::close`].
#[derive(Debug)]
pub struct Pty {
    channel: Arc<Channel>,
    reader: Option<PtyReader>,
}

impl Pty {
    /// Abre um pseudoterminal com o tamanho inicial e entrada em UTF-8.
    pub fn open(size: TerminalSize) -> Result<(Self, PtyPeer), TerminalError> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let (master, peer) = linux::open(size).map_err(|err| {
            tracing::error!(
                target: PTY,
                event = "emulator.pty.open_failed",
                component = "pty",
                pty_id = id,
                error_kind = error_kind(&err),
                error_code = err.raw_os_error(),
                recoverable = true,
                "falha ao abrir o pseudoterminal"
            );
            TerminalError::Pty(err)
        })?;
        tracing::debug!(
            target: PTY,
            event = "emulator.pty.opened",
            component = "pty",
            pty_id = id,
            "pseudoterminal aberto"
        );
        let channel = Arc::new(Channel {
            master,
            id,
            opened: Instant::now(),
            read: AtomicU64::new(0),
            written: AtomicU64::new(0),
            resizes: AtomicU64::new(0),
        });
        let reader = Some(PtyReader(channel.clone()));
        Ok((Self { channel, reader }, PtyPeer { fd: peer, id }))
    }

    /// Entrega o leitor da saída do programa. Só existe um, para que dois
    /// leitores não dividam os bytes entre si. As chamadas seguintes devolvem
    /// `None`.
    pub fn take_reader(&mut self) -> Option<PtyReader> {
        self.reader.take()
    }

    /// Cria um escritor para a entrada do programa.
    pub fn writer(&self) -> PtyWriter {
        PtyWriter(self.channel.clone())
    }

    /// Muda o tamanho. O kernel avisa os programas em primeiro plano com
    /// `SIGWINCH` quando o valor muda.
    pub fn resize(&self, size: TerminalSize) -> Result<(), TerminalError> {
        self.channel
            .master
            .resize(size)
            .map_err(TerminalError::Pty)?;
        self.channel.resizes.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    /// Interrompe leituras e escritas em andamento e recusa as próximas.
    ///
    /// Serve para encerrar as threads mesmo que um processo em segundo plano
    /// mantenha o terminal aberto. Saída ainda não lida é descartada. O
    /// pseudoterminal é liberado quando o leitor e os escritores também forem
    /// descartados.
    pub fn close(&self) {
        self.channel.master.interrupt();
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        self.close();
    }
}

/// Ponta do programa. Descartar sem uso faz o leitor chegar ao fim.
#[derive(Debug)]
pub struct PtyPeer {
    pub(super) fd: OwnedFd,
    pub(super) id: u64,
}

/// Saída do programa.
///
/// A leitura devolve zero quando nenhum processo tem mais o terminal aberto ou
/// depois de [`Pty::close`]. O fim do programa principal não basta: processos
/// deixados em segundo plano mantêm o terminal aberto.
#[derive(Debug)]
pub struct PtyReader(Arc<Channel>);

impl Read for PtyReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.0.master.read(buffer)?;
        self.0.read.fetch_add(count as u64, Ordering::Relaxed);
        Ok(count)
    }
}

/// Entrada do programa.
///
/// A escrita espera quando o programa não está lendo, sem descartar bytes.
/// Falha com [`io::ErrorKind::BrokenPipe`] depois de [`Pty::close`] ou quando
/// ninguém mais tem o terminal aberto.
#[derive(Clone, Debug)]
pub struct PtyWriter(Arc<Channel>);

impl Write for PtyWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let count = self.0.master.write(bytes)?;
        self.0.written.fetch_add(count as u64, Ordering::Relaxed);
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Debug)]
struct Channel {
    master: Master,
    id: u64,
    opened: Instant,
    read: AtomicU64,
    written: AtomicU64,
    resizes: AtomicU64,
}

impl Drop for Channel {
    fn drop(&mut self) {
        tracing::debug!(
            target: PTY,
            event = "emulator.pty.closed",
            component = "pty",
            pty_id = self.id,
            duration_ms = self.opened.elapsed().as_millis() as u64,
            bytes_read = *self.read.get_mut(),
            bytes_written = *self.written.get_mut(),
            resizes = *self.resizes.get_mut(),
            "pseudoterminal liberado"
        );
    }
}
