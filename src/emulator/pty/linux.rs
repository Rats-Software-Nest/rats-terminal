//! Chamadas de sistema do pseudoterminal no Linux.

use super::super::TerminalSize;
use rustix::{
    event::{EventfdFlags, PollFd, PollFlags, eventfd, poll},
    io::{Errno, ioctl_fionbio, read, write},
    pty::{OpenptFlags, ioctl_tiocgptpeer, openpt, unlockpt},
    termios::{InputModes, OptionalActions, Winsize, tcgetattr, tcsetattr, tcsetwinsize},
};
use std::{io, os::fd::OwnedFd};

/// Lado mestre não bloqueante. As esperas usam `poll` junto com um eventfd,
/// que nunca é lido: depois do primeiro sinal, toda espera termina.
#[derive(Debug)]
pub(super) struct Master {
    fd: OwnedFd,
    interrupted: OwnedFd,
}

pub(super) fn open(size: TerminalSize) -> io::Result<(Master, OwnedFd)> {
    let flags = OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC;
    let fd = openpt(flags)?;
    unlockpt(&fd)?;
    // Abre a outra ponta pelo descritor. O caminho em /dev/pts pode ser de
    // outro namespace de montagem.
    let peer = ioctl_tiocgptpeer(&fd, flags)?;
    // Faz o kernel apagar caracteres inteiros na edição de linha.
    let mut attributes = tcgetattr(&peer)?;
    attributes.input_modes |= InputModes::IUTF8;
    tcsetattr(&peer, OptionalActions::Now, &attributes)?;
    ioctl_fionbio(&fd, true)?;
    let interrupted = eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?;
    let master = Master { fd, interrupted };
    master.resize(size)?;
    Ok((master, peer))
}

impl Master {
    pub(super) fn resize(&self, size: TerminalSize) -> io::Result<()> {
        let size = Winsize {
            ws_row: size.rows.get(),
            ws_col: size.columns.get(),
            ws_xpixel: size.pixel_width,
            ws_ypixel: size.pixel_height,
        };
        Ok(tcsetwinsize(&self.fd, size)?)
    }

    pub(super) fn interrupt(&self) {
        // Só falha se o contador estiver cheio, e aí as esperas já terminam.
        let _ = write(&self.interrupted, &1u64.to_ne_bytes());
    }

    /// Devolve zero no fim da saída ou depois de `interrupt`.
    pub(super) fn read(&self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        while self.wait(PollFlags::IN)?.is_some() {
            match read(&self.fd, &mut *buffer) {
                // EIO indica que ninguém mais tem a outra ponta aberta.
                Err(Errno::IO) => return Ok(0),
                Err(Errno::AGAIN | Errno::INTR) => {}
                result => return Ok(result?),
            }
        }
        Ok(0)
    }

    pub(super) fn write(&self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.is_empty() {
            return Ok(0);
        }
        while let Some(ready) = self.wait(PollFlags::OUT)? {
            // Sem a outra ponta, o kernel ainda pode aceitar os bytes, que
            // ninguém leria.
            if ready.contains(PollFlags::HUP) {
                break;
            }
            match write(&self.fd, bytes) {
                Err(Errno::IO) => return Err(io::ErrorKind::BrokenPipe.into()),
                Err(Errno::AGAIN | Errno::INTR) => {}
                result => return Ok(result?),
            }
        }
        Err(io::ErrorKind::BrokenPipe.into())
    }

    /// Espera o mestre ficar pronto. `None` depois de `interrupt`.
    fn wait(&self, flags: PollFlags) -> io::Result<Option<PollFlags>> {
        loop {
            let mut fds = [
                PollFd::new(&self.fd, flags),
                PollFd::new(&self.interrupted, PollFlags::IN),
            ];
            match poll(&mut fds, None) {
                Ok(_) => return Ok(fds[1].revents().is_empty().then(|| fds[0].revents())),
                Err(Errno::INTR) => {}
                Err(err) => return Err(err.into()),
            }
        }
    }
}
