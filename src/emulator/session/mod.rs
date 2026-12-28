//! Sessão: programa, tela, histórico, entrada e notificações reunidos.
//!
//! [`TerminalSession::spawn`] roda um programa em um pseudoterminal, no Linux.
//! [`TerminalSession::detached`] deixa o transporte dos bytes com a aplicação,
//! como em uma conexão remota ou em um teste.
//!
//! A sessão avança sozinha, em threads próprias. A aplicação espera por
//! [`TerminalEvent`]s, pede um [`TerminalSnapshot`] para desenhar e envia a
//! entrada. Nenhum método espera pelo programa, exceto
//! [`TerminalSession::terminate`].
//!
//! ```
//! # #[cfg(target_os = "linux")]
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use rats_terminal::emulator::{TerminalConfig, TerminalEvent, TerminalSession, TerminalSize};
//! use std::process::Command;
//!
//! let size = TerminalSize::new(80, 24).expect("tamanho não vazio");
//! let mut command = Command::new("/bin/sh");
//! command.args(["-c", "read nome; echo olá, $nome"]);
//! let mut session = TerminalSession::spawn(command, TerminalConfig::new(size))?;
//! session.write(b"rats\n")?;
//!
//! for event in session.take_events().expect("primeira chamada") {
//!     if let TerminalEvent::Exited(status) = event {
//!         assert!(status.success());
//!     }
//! }
//! assert_eq!(session.snapshot().rows()[1].text(), "olá, rats");
//! # Ok(())
//! # }
//! # #[cfg(not(target_os = "linux"))]
//! # fn main() {}
//! ```

mod lock;
mod marks;
mod model;
#[cfg(target_os = "linux")]
mod program;
mod queue;
mod signals;
mod snapshot;

use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{RecvError, RecvTimeoutError, TryRecvError},
    },
    time::{Duration, Instant},
};
#[cfg(target_os = "linux")]
use std::{
    io,
    process::{Command, ExitStatus},
};

use tracing::Span;

use super::{
    Block, TerminalConfig, TerminalError, TerminalEvent, TerminalSize,
    diagnostics::SESSION,
    grid::{Position, Query, Screen, SelectionMode, TextRange},
    input::encode,
};
use lock::FairMutex;
pub(super) use marks::{Mark, decode_command};
use model::{Effects, Model};
#[cfg(target_os = "linux")]
use program::Program;
use queue::InputQueue;
use signals::Signals;
pub use snapshot::TerminalSnapshot;

/// Trecho aplicado de cada vez, para que uma saída volumosa não segure a trava.
const CHUNK: usize = 4096;

/// Respostas que podem esperar o programa. Bem menor que o limite da entrada,
/// para que elas não impeçam o usuário de digitar.
const REPLY_LIMIT: usize = 64 * 1024;

/// Um terminal emulado, independente de qualquer outro.
///
/// Pode ser compartilhado entre threads. Descartar encerra o programa com
/// `SIGKILL` e espera as threads da sessão. Use [`Self::terminate`] antes para
/// dar tempo de ele salvar o estado.
pub struct TerminalSession {
    id: u64,
    shared: Arc<Shared>,
    events: Option<TerminalEvents>,
    #[cfg(target_os = "linux")]
    program: Option<Program>,
    span: Span,
    opened: Instant,
}

struct Shared {
    model: FairMutex<Model>,
    input: InputQueue,
    signals: Signals,
    replies_dropped: AtomicBool,
}

impl TerminalSession {
    /// Bytes de entrada que podem esperar o programa. Acima disso, novas
    /// entradas são recusadas com [`TerminalError::InputFull`].
    pub const INPUT_LIMIT: usize = 1024 * 1024;

    /// Inicia um comando em um pseudoterminal.
    ///
    /// Se o comando não definir `TERM`, a sessão usa `TERM=xterm-256color` e
    /// `COLORTERM=truecolor`, porque os valores herdados descrevem o terminal de
    /// quem chamou.
    #[cfg(target_os = "linux")]
    pub fn spawn(command: Command, config: TerminalConfig) -> Result<Self, TerminalError> {
        let size = config.size;
        let (mut session, transport) = Self::detached(config)?;
        let program = {
            let _span = session.span.enter();
            Program::start(command, size, transport)
        };
        session.program = Some(program?);
        Ok(session)
    }

    /// Cria uma sessão sem programa. A aplicação entrega a saída e busca a
    /// entrada pelo [`Transport`].
    pub fn detached(config: TerminalConfig) -> Result<(Self, Transport), TerminalError> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let shared = Arc::new(Shared {
            model: FairMutex::new(Model::new(config)?),
            input: InputQueue::default(),
            signals: Signals::default(),
            replies_dropped: AtomicBool::new(false),
        });
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let span = tracing::info_span!(target: SESSION, "emulator.session", session_id = id);
        span.in_scope(|| {
            tracing::debug!(
                target: SESSION,
                event = "emulator.session.opened",
                component = "session",
                session_id = id,
                "sessão criada"
            );
        });
        let transport = Transport {
            output: ProgramOutput {
                shared: shared.clone(),
            },
            input: ProgramInput {
                shared: shared.clone(),
            },
        };
        let session = Self {
            id,
            events: Some(TerminalEvents {
                shared: shared.clone(),
            }),
            shared,
            #[cfg(target_os = "linux")]
            program: None,
            span,
            opened: Instant::now(),
        };
        Ok((session, transport))
    }

    /// Número da sessão, único no processo. É o `session_id` dos logs.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// PID do programa. `None` em uma sessão sem programa.
    #[cfg(target_os = "linux")]
    pub fn process_id(&self) -> Option<u32> {
        self.program.as_ref().map(Program::id)
    }

    /// Entrega as notificações. Só existe um receptor, para que dois não as
    /// dividam entre si. As chamadas seguintes devolvem `None`.
    pub fn take_events(&mut self) -> Option<TerminalEvents> {
        self.events.take()
    }

    /// Copia o que está visível agora.
    pub fn snapshot(&self) -> TerminalSnapshot {
        self.shared.model.lock().snapshot()
    }

    /// Comandos concluídos, do mais antigo para o mais recente. A lista muda
    /// quando chega [`TerminalEvent::Blocks`].
    ///
    /// Copiar a lista não copia o conteúdo. Os mais antigos saem ao passar de
    /// [`Block::COUNT_LIMIT`] ou de [`Block::CELL_LIMIT`], e todos saem quando o
    /// programa apaga o histórico, como faz o `clear`.
    pub fn blocks(&self) -> Vec<Arc<Block>> {
        self.shared.model.lock().blocks()
    }

    /// Envia um evento do usuário, traduzido conforme os modos do programa por
    /// [`input::encode`](encode). Eventos que não são para ele são ignorados.
    pub fn send(&self, event: &rats_input::Event) -> Result<(), TerminalError> {
        let bytes = encode(event, self.shared.model.lock().screen().modes());
        bytes.map_or(Ok(()), |bytes| self.write(&bytes))
    }

    /// Envia bytes ao programa, sem tradução. Não espera: os bytes entram inteiros
    /// na fila ou são recusados.
    pub fn write(&self, bytes: &[u8]) -> Result<(), TerminalError> {
        self.shared.input.push(bytes, Self::INPUT_LIMIT)
    }

    /// Muda o tamanho da tela e avisa o programa. Se falhar, nada muda.
    pub fn resize(&self, size: TerminalSize) -> Result<(), TerminalError> {
        // Sob uma só trava: o que o programa desenhar no tamanho novo só é
        // aplicado depois que a tela mudar.
        let mut model = self.shared.model.lock();
        Screen::check(size)?;
        #[cfg(target_os = "linux")]
        if let Some(program) = &self.program {
            program.resize(size)?;
        }
        model.resize(size)?;
        drop(model);
        self.shared.signals.changed(None, false);
        Ok(())
    }

    /// Move a visão pelo histórico. Positivo sobe, negativo desce, e os limites
    /// são respeitados. Enquanto ela está acima do fim, a saída nova não a move.
    /// Sem efeito na tela alternativa.
    pub fn scroll(&self, lines: isize) {
        let changed = self.shared.model.lock().scroll(lines);
        if changed {
            self.shared.signals.changed(None, false);
        }
    }

    /// Volta a visão para a tela atual.
    pub fn scroll_to_end(&self) {
        let changed = self.shared.model.lock().scroll_to_end();
        if changed {
            self.shared.signals.changed(None, false);
        }
    }

    /// Leva a visão até uma linha, se ela não está visível. Serve para mostrar o
    /// que [`Self::find`] encontrou. Sem efeito na tela alternativa.
    pub fn scroll_to(&self, line: i64) {
        let changed = self.shared.model.lock().scroll_to(line);
        if changed {
            self.shared.signals.changed(None, false);
        }
    }

    /// Começa uma seleção, no lugar da anterior. Em
    /// [`SelectionMode::Character`], nada fica selecionado até
    /// [`Self::extend_selection`].
    ///
    /// A seleção acompanha o texto quando a tela rola ou muda de tamanho. Ela é
    /// desfeita quando a tela é limpa, quando o programa troca entre a tela
    /// principal e a alternativa e quando a alternativa muda de tamanho. Se o
    /// programa escrever por cima, ela passa a valer para o texto novo.
    pub fn start_selection(&self, origin: Position, mode: SelectionMode) {
        self.select(|model| model.start_selection(origin, mode));
    }

    /// Leva a seleção até uma posição, incluindo a célula dela. Sem efeito se
    /// nenhuma começou.
    pub fn extend_selection(&self, head: Position) {
        self.select(|model| model.extend_selection(head));
    }

    /// Seleciona a tela e o histórico. Na tela alternativa, só ela.
    pub fn select_all(&self) {
        self.select(Model::select_all);
    }

    fn select(&self, change: impl FnOnce(&mut Model)) {
        change(&mut self.shared.model.lock());
        self.shared.signals.changed(None, false);
    }

    pub fn clear_selection(&self) {
        let cleared = self.shared.model.lock().clear_selection();
        if cleared {
            self.shared.signals.changed(None, false);
        }
    }

    /// Copia o texto selecionado, sem estilos. `None` se não há nenhum.
    ///
    /// Uma linha dividida só pela margem sai inteira, e os espaços no fim das
    /// linhas ficam de fora.
    pub fn selected_text(&self) -> Option<String> {
        self.shared.model.lock().selected_text()
    }

    /// Procura na tela e no histórico, do mais antigo para o mais recente. Na
    /// tela alternativa, só nela.
    ///
    /// Os trechos continuam certos enquanto a tela rola. Depois de uma mudança de
    /// largura ou de saída nova, procure de novo. Acima de
    /// [`Query::MATCH_LIMIT`], só os mais recentes são devolvidos. A sessão espera
    /// durante a busca, então não a repita a cada evento.
    pub fn find(&self, query: &Query) -> Vec<TextRange> {
        self.shared.model.lock().find(query)
    }

    /// Encerra o programa como o fechamento de uma janela, conforme
    /// [`Process::terminate`](super::process::Process::terminate), e espera por
    /// ele. `None` em uma sessão sem programa.
    #[cfg(target_os = "linux")]
    pub fn terminate(&self, grace: Duration) -> Result<Option<ExitStatus>, TerminalError> {
        let _span = self.span.enter();
        self.program
            .as_ref()
            .map(|program| program.terminate(grace))
            .transpose()
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _span = self.span.enter();
        self.shared.input.close();
        #[cfg(target_os = "linux")]
        drop(self.program.take());
        self.shared.signals.close();
        tracing::debug!(
            target: SESSION,
            event = "emulator.session.closed",
            component = "session",
            session_id = self.id,
            duration_ms = self.opened.elapsed().as_millis() as u64,
            "sessão encerrada"
        );
    }
}

impl fmt::Debug for TerminalSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // O conteúdo da tela fica de fora.
        f.debug_struct("TerminalSession")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl Shared {
    fn feed(&self, bytes: &[u8]) {
        for chunk in bytes.chunks(CHUNK) {
            let mut effects = Effects::default();
            self.model.lock().advance(chunk, &mut effects);
            if effects.blocks {
                self.signals.blocks_changed();
            }
            self.signals.changed(effects.title, effects.bell);
            if !effects.replies.is_empty() {
                self.reply(&effects.replies);
            }
        }
    }

    /// Um programa que pergunta sem ler as respostas não pode parar a sessão nem
    /// ocupar memória sem limite.
    fn reply(&self, replies: &[u8]) {
        let full = matches!(
            self.input.push(replies, REPLY_LIMIT),
            Err(TerminalError::InputFull)
        );
        if full && !self.replies_dropped.swap(true, Ordering::Relaxed) {
            tracing::warn!(
                target: SESSION,
                event = "emulator.session.replies_dropped",
                component = "session",
                recoverable = true,
                "o programa não lê a entrada e respostas foram descartadas; não haverá outro aviso"
            );
        }
    }
}

/// Notificações de uma sessão, em lote: um evento por tipo de mudança.
///
/// Como iterador, espera pelo próximo e termina quando não haverá outros: a saída
/// acabou e o programa terminou, ou a sessão foi descartada.
pub struct TerminalEvents {
    shared: Arc<Shared>,
}

impl TerminalEvents {
    /// Espera pelo próximo evento. Falha quando não haverá outros.
    pub fn recv(&self) -> Result<TerminalEvent, RecvError> {
        self.shared.signals.next(None).map_err(|_| RecvError)
    }

    pub fn recv_timeout(&self, timeout: Duration) -> Result<TerminalEvent, RecvTimeoutError> {
        self.shared.signals.next(Some(timeout))
    }

    pub fn try_recv(&self) -> Result<TerminalEvent, TryRecvError> {
        self.shared.signals.try_next()
    }
}

impl Iterator for TerminalEvents {
    type Item = TerminalEvent;

    fn next(&mut self) -> Option<TerminalEvent> {
        self.recv().ok()
    }
}

impl fmt::Debug for TerminalEvents {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TerminalEvents").finish_non_exhaustive()
    }
}

/// O lado do programa em uma sessão sem pseudoterminal. As duas partes podem
/// ficar em threads diferentes.
#[derive(Debug)]
pub struct Transport {
    pub output: ProgramOutput,
    pub input: ProgramInput,
}

/// Recebe o que o programa escreve. Descartar avisa que a saída acabou.
pub struct ProgramOutput {
    shared: Arc<Shared>,
}

impl ProgramOutput {
    /// Aplica bytes à sessão, divididos em qualquer ponto.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.shared.feed(bytes);
    }

    #[cfg(target_os = "linux")]
    fn fail(&self, err: io::Error) {
        tracing::error!(
            target: SESSION,
            event = "emulator.session.read_failed",
            component = "session",
            error_kind = super::diagnostics::error_kind(&err),
            error_code = err.raw_os_error(),
            recoverable = false,
            "falha ao ler a saída do programa"
        );
        self.shared.signals.failed(TerminalError::Pty(err));
    }
}

impl Drop for ProgramOutput {
    fn drop(&mut self) {
        self.shared.signals.output_ended();
    }
}

impl fmt::Debug for ProgramOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProgramOutput").finish_non_exhaustive()
    }
}

/// Entrega o que o programa deve ler: a entrada do usuário e as respostas do
/// terminal. Descartar faz a sessão recusar novas entradas.
pub struct ProgramInput {
    shared: Arc<Shared>,
}

impl ProgramInput {
    /// Espera por bytes e leva todos os pendentes. `None` depois que a sessão
    /// foi descartada.
    pub fn recv(&mut self) -> Option<Vec<u8>> {
        self.shared.input.wait()
    }

    /// Leva os bytes pendentes, sem esperar. Vazio se não há nenhum.
    pub fn take(&mut self) -> Vec<u8> {
        self.shared.input.take()
    }
}

impl Drop for ProgramInput {
    fn drop(&mut self) {
        self.shared.input.close();
    }
}

impl fmt::Debug for ProgramInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProgramInput").finish_non_exhaustive()
    }
}
