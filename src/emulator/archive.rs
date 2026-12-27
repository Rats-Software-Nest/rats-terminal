//! Comandos concluídos guardados em disco, só se a aplicação pedir.
//!
//! O arquivo é uma saída de terminal: cada registro é um cabeçalho em OSC, a
//! saída com os seus estilos em SGR e um OSC de fim. O texto da grade não tem
//! caracteres de controle, então ele não consegue imitar um cabeçalho, e o parser
//! da sessão serve também para a leitura.

use std::{
    ffi::OsString,
    fmt::{self, Write as _},
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    ops::Range,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use super::{
    Block, TerminalSize,
    grid::{CellWidth, Color, Place, Row, Screen, Style, Underline},
    session::decode_command,
    vt::{Event, Parser, interpret},
};

/// Começo de cada registro. O número é a versão do formato.
const HEADER: &[u8] = b"\x1b]rats-block;1;";
const FOOTER: &[u8] = b"\x1b]rats-block-end\x1b\\";

/// O que um [`BlockArchive`] pode manter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retention {
    /// Tamanho máximo do arquivo. Os registros mais antigos saem primeiro.
    pub max_bytes: u64,
    /// Idade máxima de um registro, contada do começo do comando.
    pub max_age: Duration,
}

/// Arquivo com comandos concluídos e as suas saídas.
///
/// Nada é gravado sozinho: a aplicação escolhe o que guardar, com
/// [`Self::append`]. As saídas podem ter segredos e ficam no disco sem
/// criptografia. No Unix, só o usuário pode ler o arquivo.
///
/// Vários processos podem usar o mesmo arquivo. Todos os métodos esperam pelo
/// disco e uns pelos outros, então não os chame na thread da interface.
///
/// ```no_run
/// use rats_terminal::emulator::{BlockArchive, Retention, TerminalSession};
/// use std::time::Duration;
///
/// # fn save(session: &TerminalSession) -> std::io::Result<()> {
/// let archive = BlockArchive::open(
///     "/home/ana/.local/state/rats/term/blocos",
///     Retention {
///         max_bytes: 16 * 1024 * 1024,
///         max_age: Duration::from_secs(30 * 24 * 60 * 60),
///     },
/// )?;
/// for block in session.blocks() {
///     archive.append(&block)?;
/// }
/// let saved = archive.load()?;
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct BlockArchive {
    path: PathBuf,
    retention: Retention,
}

impl BlockArchive {
    /// Abre ou cria o arquivo e descarta o que passa da retenção. O diretório
    /// precisa existir.
    ///
    /// Ao lado do arquivo fica outro, com `.lock` no fim do nome, que organiza o
    /// acesso entre processos. Falha se o sistema de arquivos não permite travas.
    pub fn open(path: impl Into<PathBuf>, retention: Retention) -> io::Result<Self> {
        let archive = Self {
            path: path.into(),
            retention,
        };
        let _lock = archive.lock()?;
        restrict(&archive.private_file()?)?;
        archive.prune(retention.max_bytes)?;
        Ok(archive)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Guarda um comando. Devolve falso, sem gravar, se ele sozinho passa do
    /// tamanho máximo ou se já passou da idade máxima.
    pub fn append(&self, block: &Block) -> io::Result<bool> {
        let record = encode(block);
        let size = record.len() as u64;
        if size > self.retention.max_bytes || self.expired(started(&record)) {
            return Ok(false);
        }
        let _lock = self.lock()?;
        let used = self.private_file()?.metadata()?.len();
        if used + size > self.retention.max_bytes || self.expired(self.oldest()?) {
            // A folga evita reescrever o arquivo a cada comando.
            let target = self.retention.max_bytes / 4 * 3;
            self.prune(target.min(self.retention.max_bytes - size))?;
        }
        self.private_file()?.write_all(&record)?;
        Ok(true)
    }

    /// Lê os comandos guardados, na ordem em que foram gravados. Os números dos
    /// blocos são novos, a partir de 1. Registros incompletos ou expirados são
    /// ignorados.
    ///
    /// O conteúdo não é confiável, como o de uma sessão.
    pub fn load(&self) -> io::Result<Vec<Block>> {
        let content = {
            let _lock = self.lock()?;
            self.read()?
        };
        let mut blocks = Vec::new();
        for record in records(&content) {
            let record = &content[record];
            if !self.expired(started(record)) {
                blocks.extend(decode(record, blocks.len() as u64 + 1));
            }
        }
        Ok(blocks)
    }

    /// Apaga todos os comandos guardados.
    pub fn clear(&self) -> io::Result<()> {
        let _lock = self.lock()?;
        private()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&self.path)
            .map(drop)
    }

    /// O arquivo, pronto para receber um registro no fim.
    fn private_file(&self) -> io::Result<File> {
        private().append(true).create(true).open(&self.path)
    }

    /// Acesso exclusivo entre processos, até ser descartado.
    fn lock(&self) -> io::Result<File> {
        let file = private()
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.beside(".lock"))?;
        file.lock()?;
        Ok(file)
    }

    fn beside(&self, suffix: &str) -> PathBuf {
        let mut name = OsString::from(&self.path);
        name.push(suffix);
        name.into()
    }

    /// Lê o fim do arquivo, até o tamanho máximo.
    fn read(&self) -> io::Result<Vec<u8>> {
        let mut file = match File::open(&self.path) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            file => file?,
        };
        let excess = file
            .metadata()?
            .len()
            .saturating_sub(self.retention.max_bytes);
        file.seek(SeekFrom::Start(excess))?;
        let mut content = Vec::new();
        file.take(self.retention.max_bytes)
            .read_to_end(&mut content)?;
        Ok(content)
    }

    /// Começo do registro mais antigo.
    fn oldest(&self) -> io::Result<Option<SystemTime>> {
        let mut header = Vec::new();
        File::open(&self.path)?.take(64).read_to_end(&mut header)?;
        Ok(started(&header))
    }

    fn expired(&self, started: Option<SystemTime>) -> bool {
        // Um começo no futuro vem de um relógio que foi atrasado.
        started
            .and_then(|started| started.elapsed().ok())
            .is_some_and(|age| age > self.retention.max_age)
    }

    /// Reescreve o arquivo só com os registros válidos mais recentes, até
    /// `max_bytes`, se há algo a tirar.
    fn prune(&self, max_bytes: u64) -> io::Result<()> {
        let content = self.read()?;
        let mut kept: Vec<Range<usize>> = Vec::new();
        let mut size = 0;
        for record in records(&content).into_iter().rev() {
            if self.expired(started(&content[record.clone()])) {
                continue;
            }
            size += record.len() as u64;
            if size > max_bytes {
                break;
            }
            kept.push(record);
        }
        let kept_bytes: usize = kept.iter().map(Range::len).sum();
        if kept_bytes as u64 == fs::metadata(&self.path)?.len() {
            return Ok(());
        }
        // Uma interrupção não pode deixar o arquivo pela metade.
        let partial = self.beside(".partial");
        let mut file = private()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&partial)?;
        for record in kept.into_iter().rev() {
            file.write_all(&content[record])?;
        }
        file.sync_all()?;
        drop(file);
        fs::rename(&partial, &self.path)
    }
}

impl fmt::Debug for BlockArchive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // O caminho pode ter o nome do usuário.
        f.debug_struct("BlockArchive")
            .field("retention", &self.retention)
            .finish_non_exhaustive()
    }
}

/// Arquivos novos só podem ser lidos pelo usuário.
fn private() -> OpenOptions {
    #[cfg(unix)]
    return std::os::unix::fs::OpenOptionsExt::mode(&mut OpenOptions::new(), 0o600).clone();
    #[cfg(not(unix))]
    OpenOptions::new()
}

/// Vale também para um arquivo que já existia.
#[cfg_attr(not(unix), allow(unused_variables, clippy::unnecessary_wraps))]
fn restrict(file: &File) -> io::Result<()> {
    #[cfg(unix)]
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    Ok(())
}

/// Registros completos. Uma gravação interrompida deixa um sem fim, que termina
/// onde o seguinte começa.
fn records(content: &[u8]) -> Vec<Range<usize>> {
    let mut starts = find(content, HEADER).peekable();
    let mut records = Vec::new();
    while let Some(start) = starts.next() {
        let limit = starts.peek().copied().unwrap_or(content.len());
        if let Some(end) = find(&content[start..limit], FOOTER).next() {
            records.push(start..start + end + FOOTER.len());
        }
    }
    records
}

fn find<'a>(content: &'a [u8], wanted: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    // Os dois marcadores começam com ESC, que é raro no meio do texto.
    content
        .iter()
        .enumerate()
        .filter(move |(at, byte)| **byte == wanted[0] && content[*at..].starts_with(wanted))
        .map(|(at, _)| at)
}

/// Quando o comando começou, lido só do cabeçalho.
fn started(record: &[u8]) -> Option<SystemTime> {
    let digits = record.strip_prefix(HEADER)?.split(|byte| *byte == b';');
    time(number(digits.into_iter().next()?)?)
}

fn time(micros: u64) -> Option<SystemTime> {
    UNIX_EPOCH.checked_add(Duration::from_micros(micros))
}

fn number<T: std::str::FromStr>(digits: &[u8]) -> Option<T> {
    std::str::from_utf8(digits).ok()?.parse().ok()
}

/// Campos do cabeçalho: começo e duração em microssegundos, código de saída,
/// avisos e comando. O comando vem por último.
fn encode(block: &Block) -> Vec<u8> {
    let started = block
        .started_at()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let mut record = String::from_utf8_lossy(HEADER).into_owned();
    let code = block.exit_code().map(|code| code.to_string());
    let flags = [
        (block.is_truncated(), "t"),
        (block.used_alternate_screen(), "a"),
    ];
    let flags: String = flags
        .into_iter()
        .filter_map(|(set, flag)| set.then_some(flag))
        .collect();
    let _ = write!(
        record,
        "{};{};{};{flags};",
        started.as_micros(),
        block.duration().as_micros(),
        code.unwrap_or_default(),
    );
    for character in block.command().unwrap_or_default().chars() {
        match character {
            '\n' | '\t' | '%' => {
                let _ = write!(record, "%{:02X}", u32::from(character));
            }
            _ => record.push(character),
        }
    }
    record.push_str("\x1b\\");
    for line in block.lines() {
        encode_line(line, &mut record);
    }
    let mut record = record.into_bytes();
    record.extend_from_slice(FOOTER);
    record
}

fn encode_line(line: &Row, record: &mut String) {
    let mut style = Style::default();
    for cell in line.cells() {
        if cell.width() == CellWidth::Spacer {
            continue;
        }
        if *cell.style() != style {
            style = *cell.style();
            encode_style(&style, record);
        }
        record.push(cell.character());
        record.push_str(cell.combining());
    }
    // Rolar com uma cor de fundo pintaria a linha seguinte.
    if style != Style::default() {
        record.push_str("\x1b[m");
    }
    record.push_str("\r\n");
}

fn encode_style(style: &Style, record: &mut String) {
    record.push_str("\x1b[0");
    let underline = match style.underline {
        Underline::None => "",
        Underline::Single => ";4",
        Underline::Double => ";4:2",
        Underline::Curly => ";4:3",
        Underline::Dotted => ";4:4",
        Underline::Dashed => ";4:5",
    };
    let attributes = [
        (style.bold, ";1"),
        (style.faint, ";2"),
        (style.italic, ";3"),
        (true, underline),
        (style.blink, ";5"),
        (style.inverse, ";7"),
        (style.hidden, ";8"),
        (style.strikethrough, ";9"),
        (style.overline, ";53"),
    ];
    for (_, code) in attributes.into_iter().filter(|(set, _)| *set) {
        record.push_str(code);
    }
    let colors = [
        (38, style.foreground),
        (48, style.background),
        (58, style.underline_color),
    ];
    for (target, color) in colors {
        let _ = match color {
            Color::Default => Ok(()),
            Color::Indexed(index) => write!(record, ";{target}:5:{index}"),
            Color::Rgb(red, green, blue) => {
                write!(record, ";{target}:2::{red}:{green}:{blue}")
            }
        };
    }
    record.push('m');
}

/// Lê um registro completo. `None` se o cabeçalho não faz sentido.
fn decode(record: &[u8], id: u64) -> Option<Block> {
    // A largura só muda quantas vezes as linhas são divididas e reunidas.
    let size = TerminalSize::new(256, 2)?;
    let mut screen = Screen::with_history(size, usize::MAX).ok()?;
    screen.set_anchor(Place::Output);
    let mut header = None;
    let mut replies = Vec::new();
    Parser::new().advance(record, |event| match event {
        Event::Osc(data) => {
            if let Some(fields) = data.strip_prefix(&HEADER[2..]) {
                header = Some(fields.to_vec());
            }
        }
        event => {
            interpret(&mut screen, event, &mut replies);
            replies.clear();
        }
    });
    let header = header?;
    let mut fields = header.splitn(5, |byte| *byte == b';');
    let started_at = time(number(fields.next()?)?)?;
    let duration = Duration::from_micros(number(fields.next()?)?);
    let exit_code = number(fields.next()?);
    let flags = fields.next()?;
    let command = decode_command(fields.next()?);
    let (lines, truncated) = screen.text_since(Place::Output);
    Some(Block::restored(
        id,
        command,
        exit_code,
        started_at,
        duration,
        lines,
        truncated || flags.contains(&b't'),
        flags.contains(&b'a'),
    ))
}
