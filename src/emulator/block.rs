//! Comandos concluídos, guardados fora da grade.

use std::{
    collections::VecDeque,
    fmt,
    num::NonZeroU16,
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};

use super::{
    diagnostics::SESSION,
    grid::{Place, Query, Row, Screen, TextRange, rewrap},
    session::Mark,
};

/// Um comando concluído e a saída dele.
///
/// O bloco é uma cópia: não muda quando a tela é limpa, rola ou muda de tamanho.
/// As marcas vêm da saída do programa, que pode forjá-las. Não execute de novo um
/// comando sem que o usuário confirme.
#[derive(Clone)]
pub struct Block {
    id: u64,
    command: Arc<RunningCommand>,
    exit_code: Option<i32>,
    duration: Duration,
    lines: Vec<Row>,
    truncated: bool,
    full_screen: bool,
}

impl Block {
    /// Blocos guardados por sessão.
    pub const COUNT_LIMIT: usize = 1000;

    /// Células guardadas em todos os blocos de uma sessão. O bloco mais recente é
    /// mantido mesmo que passe disso sozinho.
    pub const CELL_LIMIT: usize = 2_000_000;

    /// Número do bloco, crescente na sessão.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// O que o usuário digitou, se o shell informou. Pode ter várias linhas.
    pub fn command(&self) -> Option<&str> {
        self.command.command()
    }

    /// Código de saída. `None` se o shell não informou, ou se outro comando
    /// começou sem que este tivesse terminado.
    pub const fn exit_code(&self) -> Option<i32> {
        self.exit_code
    }

    pub fn started_at(&self) -> SystemTime {
        self.command.started_at()
    }

    pub const fn duration(&self) -> Duration {
        self.duration
    }

    /// Saída, com os estilos. Cada linha vai até onde o programa mudou de linha,
    /// qualquer que fosse a largura da tela, e não tem os espaços do fim.
    pub fn lines(&self) -> &[Row] {
        &self.lines
    }

    /// Saída dividida em linhas de até `columns` células, para desenhar.
    pub fn rows(&self, columns: NonZeroU16) -> Vec<Row> {
        rewrap(&self.lines, usize::from(columns.get()))
    }

    /// Saída como texto, sem estilos, com uma quebra entre as linhas.
    pub fn text(&self) -> String {
        let lines: Vec<String> = self.lines.iter().map(Row::text).collect();
        lines.join("\n")
    }

    /// Procura na saída. O número da linha é o índice em [`Self::lines`]. Acima de
    /// [`Query::MATCH_LIMIT`], só os últimos trechos são devolvidos.
    pub fn find(&self, query: &Query) -> Vec<TextRange> {
        query.find((0..).zip(&self.lines))
    }

    /// Faltam linhas do começo, que saíram do histórico antes de o comando
    /// terminar.
    pub const fn is_truncated(&self) -> bool {
        self.truncated
    }

    /// O comando usou a tela alternativa, como o vim. O que apareceu nela não faz
    /// parte da saída.
    pub const fn used_alternate_screen(&self) -> bool {
        self.full_screen
    }

    /// Bloco lido de um arquivo.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn restored(
        id: u64,
        command: Option<String>,
        exit_code: Option<i32>,
        started_at: SystemTime,
        duration: Duration,
        lines: Vec<Row>,
        truncated: bool,
        full_screen: bool,
    ) -> Self {
        Self {
            id,
            command: Arc::new(RunningCommand {
                command,
                started_at,
            }),
            exit_code,
            duration,
            lines,
            truncated,
            full_screen,
        }
    }

    /// Uma linha vazia também ocupa memória.
    fn cost(&self) -> usize {
        self.lines.iter().map(|row| row.cells().len().max(1)).sum()
    }
}

impl fmt::Debug for Block {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // O comando e a saída ficam de fora.
        f.debug_struct("Block")
            .field("id", &self.id)
            .field("exit_code", &self.exit_code)
            .field("duration", &self.duration)
            .field("lines", &self.lines.len())
            .finish_non_exhaustive()
    }
}

/// Um comando que o shell começou.
pub struct RunningCommand {
    command: Option<String>,
    started_at: SystemTime,
}

impl RunningCommand {
    /// O que o usuário digitou, se o shell informou. Pode ter várias linhas.
    pub fn command(&self) -> Option<&str> {
        self.command.as_deref()
    }

    pub const fn started_at(&self) -> SystemTime {
        self.started_at
    }
}

impl fmt::Debug for RunningCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RunningCommand")
            .field("started_at", &self.started_at)
            .finish_non_exhaustive()
    }
}

/// Blocos de uma sessão e o comando em execução.
#[derive(Default)]
pub(super) struct Blocks {
    finished: VecDeque<Arc<Block>>,
    cells: usize,
    count: u64,
    running: Option<Running>,
}

struct Running {
    command: Arc<RunningCommand>,
    started: Instant,
    /// Usos da tela alternativa antes de ele começar.
    alternations: u64,
}

impl Blocks {
    pub fn list(&self) -> Vec<Arc<Block>> {
        self.finished.iter().cloned().collect()
    }

    pub fn running(&self) -> Option<Arc<RunningCommand>> {
        self.running.as_ref().map(|running| running.command.clone())
    }

    /// Aplica uma marca do shell. Devolve se a lista mudou.
    pub fn mark(&mut self, mark: Mark, screen: &mut Screen) -> bool {
        // Quem ocupa a tela inteira não é o shell desta sessão.
        if screen.modes().alternate_screen {
            return false;
        }
        match mark {
            Mark::Prompt => {
                // Um prompt sem o fim do comando: outro shell assumiu o terminal.
                let finished = self.finish(None, screen);
                screen.set_anchor(Place::Prompt);
                finished
            }
            Mark::Output { command } => {
                let finished = self.finish(None, screen);
                screen.set_anchor(Place::Output);
                self.running = Some(Running {
                    command: Arc::new(RunningCommand {
                        command,
                        started_at: SystemTime::now(),
                    }),
                    started: Instant::now(),
                    alternations: screen.alternations(),
                });
                finished
            }
            Mark::Finished { exit_code } => self.finish(exit_code, screen),
        }
    }

    /// Descarta os blocos. O comando em execução continua. Devolve se havia algum.
    pub fn clear(&mut self) -> bool {
        self.cells = 0;
        !std::mem::take(&mut self.finished).is_empty()
    }

    fn finish(&mut self, exit_code: Option<i32>, screen: &Screen) -> bool {
        let Some(running) = self.running.take() else {
            return false;
        };
        let (lines, truncated) = screen.text_since(Place::Output);
        self.count += 1;
        let block = Block {
            id: self.count,
            command: running.command,
            exit_code,
            duration: running.started.elapsed(),
            lines,
            truncated,
            full_screen: screen.alternations() != running.alternations,
        };
        tracing::debug!(
            target: SESSION,
            event = "emulator.block.captured",
            component = "block",
            block_id = block.id,
            lines = block.lines.len(),
            truncated,
            duration_ms = block.duration.as_millis() as u64,
            "comando concluído guardado"
        );
        self.cells += block.cost();
        self.finished.push_back(Arc::new(block));
        while self.finished.len() > Block::COUNT_LIMIT
            || (self.cells > Block::CELL_LIMIT && self.finished.len() > 1)
        {
            if let Some(oldest) = self.finished.pop_front() {
                self.cells -= oldest.cost();
            }
        }
        true
    }
}
