//! Programa que roda dentro do pseudoterminal.

use super::{
    TerminalError,
    diagnostics::{PROCESS, error_kind},
    pty::PtyPeer,
};
use rustix::{
    event::{EventfdFlags, PollFd, PollFlags, Timespec, eventfd, poll},
    io::{Errno, write},
    process::{Pid, PidfdFlags, Signal, ioctl_tiocsctty, kill_process_group, pidfd_open, setsid},
};
use std::{
    io,
    os::{
        fd::OwnedFd,
        unix::process::{CommandExt, ExitStatusExt},
    },
    process::{Child, Command, ExitStatus},
    time::{Duration, Instant},
};

/// Programa líder da sessão do terminal.
///
/// Descartar um programa ainda ativo encerra o grupo dele com `SIGKILL` e o
/// recolhe. Use [`Process::terminate`] para dar tempo de ele salvar o estado.
#[derive(Debug)]
pub struct Process {
    child: Child,
    pid: Pid,
    /// Fica legível quando o programa termina, sem recolhê-lo.
    pidfd: OwnedFd,
    started: Instant,
    /// Presente depois de recolhido. A partir daí o PID pode ser de outro.
    status: Option<ExitStatus>,
}

impl Process {
    /// Inicia o comando com o pseudoterminal como entrada, saída, erro e
    /// terminal de controle, em uma sessão própria.
    ///
    /// Programa, argumentos, diretório e ambiente são os do comando, e o shell
    /// não é obrigatório. Defina `TERM`, porque o valor herdado descreve o
    /// terminal de quem chamou. Não use `CommandExt::process_group`, que impede
    /// a criação da sessão.
    ///
    /// Todos os sinais começam com a ação padrão, mesmo os que quem chamou ignora.
    pub fn spawn(command: Command, peer: PtyPeer) -> Result<Self, TerminalError> {
        let pty_id = peer.id;
        match start(command, peer.fd) {
            Ok(process) => {
                tracing::info!(
                    target: PROCESS,
                    event = "emulator.process.started",
                    component = "process",
                    pty_id,
                    process_id = process.id(),
                    "programa iniciado no terminal"
                );
                Ok(process)
            }
            Err(err) => {
                tracing::error!(
                    target: PROCESS,
                    event = "emulator.process.start_failed",
                    component = "process",
                    pty_id,
                    error_kind = error_kind(&err),
                    error_code = err.raw_os_error(),
                    recoverable = true,
                    "falha ao iniciar o programa"
                );
                Err(TerminalError::Process(err))
            }
        }
    }

    /// PID do programa.
    pub fn id(&self) -> u32 {
        self.child.id()
    }

    /// Observa o fim do programa sem precisar dele.
    pub(super) fn watch(&self) -> io::Result<ExitWatch> {
        Ok(ExitWatch {
            pidfd: self.pidfd.try_clone()?,
            canceled: eventfd(0, EventfdFlags::CLOEXEC | EventfdFlags::NONBLOCK)?,
        })
    }

    /// Consulta o fim do programa sem esperar.
    pub fn try_wait(&mut self) -> Result<Option<ExitStatus>, TerminalError> {
        self.wait_timeout(Duration::ZERO)
    }

    /// Espera o programa terminar.
    pub fn wait(&mut self) -> Result<ExitStatus, TerminalError> {
        self.collect().map_err(TerminalError::Process)
    }

    /// Espera até o prazo. `None` se o programa continuar ativo.
    pub fn wait_timeout(&mut self, timeout: Duration) -> Result<Option<ExitStatus>, TerminalError> {
        if self.status.is_none() && !self.exited(timeout).map_err(TerminalError::Process)? {
            return Ok(None);
        }
        self.wait().map(Some)
    }

    /// Encerra o programa como o fechamento de uma janela de terminal.
    ///
    /// Envia `SIGHUP` ao grupo do programa e, se ele não terminar no prazo,
    /// `SIGKILL`. Quem restar nesse grupo também recebe `SIGKILL`. Tarefas que
    /// um shell iniciou em outros grupos seguem a convenção dos terminais: o
    /// shell e o kernel as avisam com `SIGHUP`, e as que o ignoram, como as
    /// iniciadas com `nohup`, continuam ativas.
    ///
    /// Se o programa já tiver sido recolhido, só devolve o resultado. Um
    /// programa com outros privilégios, como `sudo`, recusa os sinais, e a
    /// chamada falha. Nesse caso, libere o [`Pty`](super::pty::Pty): o kernel
    /// envia `SIGHUP` por conta própria.
    pub fn terminate(&mut self, grace: Duration) -> Result<ExitStatus, TerminalError> {
        if self.status.is_none() {
            self.hang_up(grace).map_err(TerminalError::Process)?;
        }
        self.wait()
    }

    fn hang_up(&mut self, grace: Duration) -> io::Result<()> {
        self.signal(Signal::HUP)?;
        // Um programa parado só trata SIGHUP depois de continuar.
        self.signal(Signal::CONT)?;
        if !self.exited(grace)? {
            tracing::warn!(
                target: PROCESS,
                event = "emulator.process.killing",
                component = "process",
                process_id = self.id(),
                recoverable = true,
                "programa não terminou no prazo e será encerrado à força"
            );
        }
        self.signal(Signal::KILL)
    }

    /// Sinaliza o grupo do programa, que ainda não pode ter sido recolhido:
    /// enquanto isso, nem o PID nem o grupo são reaproveitados.
    fn signal(&self, signal: Signal) -> io::Result<()> {
        debug_assert!(self.status.is_none());
        match kill_process_group(self.pid, signal) {
            Ok(()) | Err(Errno::SRCH) => Ok(()),
            Err(err) => Err(err.into()),
        }
    }

    fn exited(&self, timeout: Duration) -> io::Result<bool> {
        let started = Instant::now();
        loop {
            // Um prazo que não cabe no kernel equivale a esperar sem limite.
            let left = Timespec::try_from(timeout.saturating_sub(started.elapsed())).ok();
            let mut fds = [PollFd::new(&self.pidfd, PollFlags::IN)];
            match poll(&mut fds, left.as_ref()) {
                Ok(count) => return Ok(count > 0),
                Err(Errno::INTR) => {}
                Err(err) => return Err(err.into()),
            }
        }
    }

    fn collect(&mut self) -> io::Result<ExitStatus> {
        if let Some(status) = self.status {
            return Ok(status);
        }
        let status = self.child.wait()?;
        self.status = Some(status);
        tracing::info!(
            target: PROCESS,
            event = "emulator.process.exited",
            component = "process",
            process_id = self.child.id(),
            duration_ms = self.started.elapsed().as_millis() as u64,
            exit_code = status.code(),
            signal = status.signal(),
            "programa do terminal terminou"
        );
        Ok(status)
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        if self.status.is_some() {
            return;
        }
        let result = self.signal(Signal::KILL).and_then(|()| self.collect());
        if let Err(err) = result {
            tracing::error!(
                target: PROCESS,
                event = "emulator.process.cleanup_failed",
                component = "process",
                process_id = self.id(),
                error_kind = error_kind(&err),
                error_code = err.raw_os_error(),
                recoverable = false,
                "programa pode ter continuado ativo ou sem ser recolhido"
            );
        }
    }
}

/// Espera pelo fim de um programa, que outra thread pode encerrar.
#[derive(Debug)]
pub(super) struct ExitWatch {
    pidfd: OwnedFd,
    canceled: OwnedFd,
}

impl ExitWatch {
    /// Verdadeiro quando o programa termina, sem recolhê-lo. Falso depois de
    /// [`Self::cancel`].
    pub(super) fn wait(&self) -> io::Result<bool> {
        loop {
            let mut fds = [
                PollFd::new(&self.canceled, PollFlags::IN),
                PollFd::new(&self.pidfd, PollFlags::IN),
            ];
            match poll(&mut fds, None) {
                Ok(_) => return Ok(fds[0].revents().is_empty()),
                Err(Errno::INTR) => {}
                Err(err) => return Err(err.into()),
            }
        }
    }

    pub(super) fn cancel(&self) {
        // Só falha se o contador estiver cheio, e aí a espera já termina.
        let _ = write(&self.canceled, &1u64.to_ne_bytes());
    }
}

fn start(mut command: Command, peer: OwnedFd) -> io::Result<Process> {
    command
        .stdin(peer.try_clone()?)
        .stdout(peer.try_clone()?)
        .stderr(peer);
    // SAFETY: entre fork e exec só são permitidas operações seguras em sinais.
    // O fechamento só faz chamadas de sistema, sem alocar nem usar locks.
    unsafe {
        command.pre_exec(|| {
            // Um sinal ignorado continua assim depois do exec, e o shell não pode
            // desfazer isso. Acontece com um terminal aberto em segundo plano por
            // um script ou com nohup, e o Ctrl+C deixaria de funcionar nele.
            for signal in 1..32 {
                // SIGKILL e SIGSTOP não mudam, e a recusa não importa.
                libc::signal(signal, libc::SIG_DFL);
            }
            setsid()?;
            ioctl_tiocsctty(rustix::stdio::stdin())?;
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    let pid = Pid::from_child(&child);
    match pidfd_open(pid, PidfdFlags::empty()) {
        Ok(pidfd) => Ok(Process {
            child,
            pid,
            pidfd,
            started: Instant::now(),
            status: None,
        }),
        Err(err) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(err.into())
        }
    }
}
