//! Integração com um Zsh de verdade. Rode com
//! `cargo test --features emulator --test emulator_zsh -- --ignored`.
#![cfg(target_os = "linux")]

use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use rats_terminal::emulator::{
    Block, TerminalConfig, TerminalSession, TerminalSize, grid::Row, shell::ZshIntegration,
};

/// Diretório próprio de cada teste.
struct Home(PathBuf);

impl Home {
    fn new(files: &[(&str, &str)]) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "zsh {}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        fs::create_dir_all(&path).unwrap();
        for (file, content) in files {
            let file = path.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        }
        Self(path)
    }

    fn command(&self) -> Command {
        let mut command = Command::new("zsh");
        command
            .env("HOME", &self.0)
            .env("LC_ALL", "C.UTF-8")
            // No Ubuntu, /etc/zsh/zshrc chama compinit, que faz uma pergunta se os
            // diretórios do sistema podem ser alterados por outros, como na CI.
            .env("skip_global_compinit", "1")
            .env_remove("ZDOTDIR")
            .current_dir(&self.0);
        command
    }

    fn open(&self, mut command: Command) -> Shell {
        let zsh = ZshIntegration::install(self.0.join("integração")).unwrap();
        assert!(zsh.apply(&mut command));
        Shell::start(command)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Shell(TerminalSession);

impl Shell {
    fn start(command: Command) -> Self {
        let config = TerminalConfig::new(TerminalSize::new(40, 10).unwrap());
        Self(TerminalSession::spawn(command, config).unwrap())
    }

    #[track_caller]
    fn wait(&self, what: &str, done: impl Fn(&TerminalSession) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done(&self.0) {
            let snapshot = self.0.snapshot();
            let rows: Vec<_> = snapshot.rows().iter().map(Row::text).collect();
            assert!(Instant::now() < deadline, "{what}: {rows:#?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Roda um comando e devolve o bloco dele.
    #[track_caller]
    fn run(&self, line: &str) -> Arc<Block> {
        let last = |session: &TerminalSession| session.blocks().last().map_or(0, |b| b.id());
        self.wait("prompt", |session| {
            let snapshot = session.snapshot();
            snapshot.live_start().is_some() && snapshot.running().is_none()
        });
        let before = last(&self.0);
        self.0.write(line.as_bytes()).unwrap();
        self.0.write(b"\r").unwrap();
        self.wait(line, |session| last(session) > before);
        self.0.blocks().pop().unwrap()
    }
}

fn texts(block: &Block) -> Vec<String> {
    block.lines().iter().map(Row::text).collect()
}

#[test]
#[ignore = "exige zsh"]
fn each_command_becomes_a_block() {
    let home = Home::new(&[(".zshrc", "PS1='%~ > '\nRPS1='direita'\n")]);
    let shell = home.open(home.command());
    let block = shell.run("print -l um 'dois é;%'");
    assert_eq!(block.command(), Some("print -l um 'dois é;%'"));
    assert_eq!(texts(&block), ["um", "dois é;%"]);
    assert_eq!(block.exit_code(), Some(0));

    let block = shell.run("(exit 7)");
    assert_eq!((texts(&block).len(), block.exit_code()), (0, Some(7)));

    // O sinal de linha incompleta do Zsh aparece na tela e não no bloco.
    let block = shell.run("printf abc; false");
    assert_eq!(
        (texts(&block), block.exit_code()),
        (vec!["abc".into()], Some(1))
    );
    shell.wait("sinal", |session| {
        session
            .snapshot()
            .rows()
            .iter()
            .any(|row| row.text().starts_with("abc") && row.text().len() == 4)
    });

    let block = shell.run("sleep 0.1");
    assert!(block.duration() >= Duration::from_millis(50));
    let block = shell.run("for n in a b; do\necho $n\ndone");
    assert_eq!(block.command(), Some("for n in a b; do\necho $n\ndone"));
    assert_eq!(texts(&block), ["a", "b"]);
}

#[test]
#[ignore = "exige zsh"]
fn long_output_is_kept_whole_while_the_window_changes() {
    let home = Home::new(&[(".zshrc", "PS1='> '\n")]);
    let shell = home.open(home.command());
    shell.wait("prompt", |session| {
        session.snapshot().live_start().is_some()
    });
    shell
        .0
        .write(b"for n in {1..1500}; do echo \"linha $n $n $n $n $n\"; done; echo fim\r")
        .unwrap();
    for columns in (5..60).chain((5..60).rev()) {
        shell
            .0
            .resize(TerminalSize::new(columns, 7).unwrap())
            .unwrap();
        std::thread::sleep(Duration::from_micros(300));
    }
    shell.wait("bloco", |session| !session.blocks().is_empty());
    let block = shell.0.blocks().remove(0);
    let lines = texts(&block);
    assert!(!block.is_truncated());
    assert_eq!(lines.len(), 1501);
    for (index, line) in lines[..1500].iter().enumerate() {
        let n = index + 1;
        assert_eq!(line, &format!("linha {n} {n} {n} {n} {n}"));
    }
}

#[test]
#[ignore = "exige zsh"]
fn the_configuration_of_the_user_still_applies() {
    let home = Home::new(&[
        (
            ".zshenv",
            "export ORDEM=env ZDOTDIR=$HOME/cfg\nalias print='echo não'\nreturn 1\n",
        ),
        (
            "cfg/.zshrc",
            "ORDEM+=-rc\nPS1='> '\nsetopt KSH_ARRAYS SH_WORD_SPLIT NO_UNSET HIST_IGNORE_SPACE\n\
             alias local='echo não' typeset='echo não'\n\
             precmd() { ORDEM+=-p$?; }\npreexec() { : }\n",
        ),
        (".zshrc", "echo errado\n"),
    ]);
    let shell = home.open(home.command());
    let block = shell.run("echo $ORDEM ${ZDOTDIR##*/} ${RATS_TERMINAL_ZDOTDIR-limpo}");
    assert_eq!(texts(&block), ["env-rc-p0 cfg limpo"]);
    let block = shell.run("(exit 4)");
    assert_eq!(block.exit_code(), Some(4));
    assert_eq!(texts(&shell.run("echo $ORDEM")), ["env-rc-p0-p0-p4"]);

    // O que fica fora do histórico não é informado.
    let block = shell.run(" echo oculto");
    assert_eq!(block.command(), None);
    assert_eq!(texts(&block), ["oculto"]);
}

#[test]
#[ignore = "exige zsh"]
fn an_existing_directory_is_given_back() {
    let home = Home::new(&[("meu/.zshrc", "PS1='> '\nA=certo\n")]);
    let mut command = home.command();
    command.env("ZDOTDIR", home.0.join("meu"));
    let shell = home.open(command);
    assert_eq!(texts(&shell.run("echo $A ${ZDOTDIR##*/}")), ["certo meu"]);
    // Um Zsh dentro do outro não tem a integração, e a saída dele fica inteira.
    shell.0.write(b"zsh -f\recho dentro\rexit\r").unwrap();
    shell.wait("fim", |session| session.blocks().len() == 2);
    let block = shell.0.blocks().pop().unwrap();
    assert_eq!(block.command(), Some("zsh -f"));
    assert!(texts(&block).contains(&"dentro".to_owned()));
}

#[test]
#[ignore = "exige zsh"]
fn works_without_the_integration() {
    let home = Home::new(&[(".zshrc", "PS1='> '\n")]);
    let shell = Shell::start(home.command());
    shell.0.write(b"echo oi\r").unwrap();
    shell.wait("saída", |session| {
        session
            .snapshot()
            .rows()
            .iter()
            .any(|row| row.text() == "oi")
    });
    assert!(shell.0.blocks().is_empty());
}

#[test]
#[ignore = "exige zsh"]
fn clear_and_full_screen_programs() {
    let home = Home::new(&[(".zshrc", "PS1='> '\n")]);
    let shell = home.open(home.command());
    shell.run("echo um");
    let block = shell.run("printf '\\e[?1049hcheia\\e[?1049l'");
    assert!(block.used_alternate_screen());
    assert!(block.lines().is_empty());
    let block = shell.run("clear");
    assert_eq!(block.command(), Some("clear"));
    assert_eq!(shell.0.blocks().len(), 1);
}

#[test]
#[ignore = "exige zsh"]
fn installing_twice_changes_nothing() {
    let home = Home::new(&[]);
    let path = home.0.join("a/b");
    ZshIntegration::install(&path).unwrap();
    let modified = || {
        fs::metadata(path.join(".zshenv"))
            .unwrap()
            .modified()
            .unwrap()
    };
    let first = modified();
    ZshIntegration::install(&path).unwrap();
    assert_eq!(modified(), first);
    fs::write(path.join(".zshenv"), "velho").unwrap();
    ZshIntegration::install(&path).unwrap();
    assert!(
        fs::read_to_string(path.join(".zshenv"))
            .unwrap()
            .contains("ZDOTDIR")
    );
    assert_eq!(fs::read_dir(&path).unwrap().count(), 2);
}
