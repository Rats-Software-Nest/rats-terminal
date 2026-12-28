//! Programa de uma sessão e as threads que o ligam a ela.

use std::{
    io::{self, Read, Write},
    process::{Command, ExitStatus},
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
    time::Duration,
};

use tracing::Span;

use super::{ProgramInput, ProgramOutput, Shared, Transport, lock::lock};
use crate::emulator::{
    TerminalError, TerminalSize,
    process::{ExitWatch, Process},
    pty::{Pty, PtyReader, PtyWriter},
};

/// Espera pelo resto da saída depois que o programa termina. Só chega ao fim
/// quando outro processo mantém o terminal aberto.
const DRAIN: Duration = Duration::from_millis(250);

pub(super) struct Program {
    id: u32,
    pty: Pty,
    /// Vazio depois do descarte da sessão.
    process: Arc<Mutex<Option<Process>>>,
    watch: Arc<ExitWatch>,
    threads: Vec<JoinHandle<()>>,
}

impl Program {
    pub fn start(
        mut command: Command,
        size: TerminalSize,
        transport: Transport,
    ) -> Result<Self, TerminalError> {
        if !command.get_envs().any(|(name, _)| name == "TERM") {
            command
                .env("TERM", "xterm-256color")
                .env("COLORTERM", "truecolor");
        }
        let (mut pty, peer) = Pty::open(size)?;
        let process = Process::spawn(command, peer)?;
        let watch = Arc::new(process.watch().map_err(TerminalError::Process)?);
        let reader = pty.take_reader();
        let writer = pty.writer();
        let mut program = Self {
            id: process.id(),
            pty,
            process: Arc::new(Mutex::new(Some(process))),
            watch,
            threads: Vec::with_capacity(3),
        };
        // Se uma thread não puder ser criada, o descarte encerra as anteriores e
        // o programa.
        let shared = transport.output.shared.clone();
        shared.signals.started();
        let (process, watch) = (program.process.clone(), program.watch.clone());
        program.thread("rats-term-exit", move || report(&shared, &process, &watch))?;
        let Transport { output, input } = transport;
        program.thread("rats-term-write", move || write(input, writer))?;
        if let Some(reader) = reader {
            program.thread("rats-term-read", move || read(reader, output))?;
        }
        Ok(program)
    }

    fn thread(
        &mut self,
        name: &str,
        run: impl FnOnce() + Send + 'static,
    ) -> Result<(), TerminalError> {
        let span = Span::current();
        let thread = thread::Builder::new()
            .name(name.into())
            .spawn(move || span.in_scope(run))
            .map_err(TerminalError::Thread)?;
        self.threads.push(thread);
        Ok(())
    }

    pub const fn id(&self) -> u32 {
        self.id
    }

    pub fn resize(&self, size: TerminalSize) -> Result<(), TerminalError> {
        self.pty.resize(size)
    }

    pub fn terminate(&self, grace: Duration) -> Result<ExitStatus, TerminalError> {
        match &mut *lock(&self.process) {
            Some(process) => process.terminate(grace),
            // Só fica vazio durante o descarte, que exige acesso exclusivo.
            None => Err(TerminalError::Closed),
        }
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        // Encerra o programa e interrompe as três threads, na ordem em que cada
        // passo libera o seguinte. Um programa que recusa o sinal não as prende.
        drop(lock(&self.process).take());
        self.pty.close();
        self.watch.cancel();
        for thread in self.threads.drain(..) {
            // Um pânico já foi relatado pela própria thread.
            let _ = thread.join();
        }
    }
}

fn read(mut reader: PtyReader, mut output: ProgramOutput) {
    let mut buffer = [0; 16 * 1024];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => return,
            Ok(count) => output.feed(&buffer[..count]),
            Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
            Err(err) => return output.fail(err),
        }
    }
}

/// Termina quando a sessão é descartada ou ninguém mais pode ler a entrada.
fn write(mut input: ProgramInput, mut writer: PtyWriter) {
    while let Some(bytes) = input.recv() {
        if writer.write_all(&bytes).is_err() {
            return;
        }
    }
}

fn report(shared: &Shared, process: &Mutex<Option<Process>>, watch: &ExitWatch) {
    let result = match watch.wait() {
        Ok(false) => return,
        Ok(true) => lock(process).as_mut().map(Process::wait).transpose(),
        Err(err) => Err(TerminalError::Process(err)),
    };
    shared.signals.wait_output(DRAIN);
    match result {
        Ok(status) => shared.signals.exited(status),
        Err(err) => {
            shared.signals.failed(err);
            shared.signals.exited(None);
        }
    }
}
