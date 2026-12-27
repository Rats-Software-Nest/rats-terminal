//! Comandos guardados em disco: ida e volta, retenção e arquivos estragados.

use std::{fs, io::Write as _, path::PathBuf, sync::Arc, thread, time::Duration};

use proptest::{collection::vec, prelude::*};
use rats_terminal::emulator::{
    Block, BlockArchive, Retention, TerminalConfig, TerminalSession, TerminalSize,
};

const FOREVER: Retention = Retention {
    max_bytes: 1024 * 1024,
    max_age: Duration::MAX,
};

/// Diretório próprio, apagado no fim.
struct Directory(PathBuf);

impl Directory {
    fn new(name: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("archive-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self) -> PathBuf {
        self.0.join("blocos")
    }

    fn open(&self, retention: Retention) -> BlockArchive {
        BlockArchive::open(self.file(), retention).unwrap()
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn block(command: &str, output: &str, code: &str) -> Arc<Block> {
    let size = TerminalSize::new(20, 5).unwrap();
    let (session, mut transport) = TerminalSession::detached(TerminalConfig::new(size)).unwrap();
    let text = format!("\x1b]133;C;cmdline_url={command}\x07{output}\x1b]133;D;{code}\x07");
    transport.output.feed(text.as_bytes());
    session.blocks().remove(0)
}

fn commands(blocks: &[Block]) -> Vec<&str> {
    blocks
        .iter()
        .map(|block| block.command().unwrap())
        .collect()
}

#[test]
fn restores_what_was_saved() {
    let directory = Directory::new("restores");
    let archive = directory.open(FOREVER);
    assert!(archive.load().unwrap().is_empty());
    let saved = [
        block(
            "echo%20%25%3B%0A%09é",
            "a\x1b[1;4:3;38;5;200;48;2;1;2;3;58:5:9mb世\x1b[m\r\n\r\nfim",
            "3",
        ),
        block("", "\x1b[?1049hnada\x1b[?1049l", ""),
    ];
    for block in &saved {
        assert!(archive.append(block).unwrap());
    }
    let loaded = directory.open(FOREVER).load().unwrap();
    assert_eq!(loaded.len(), 2);
    for (index, (saved, loaded)) in saved.iter().zip(&loaded).enumerate() {
        assert_eq!(loaded.id(), index as u64 + 1);
        assert_eq!(loaded.command(), saved.command());
        assert_eq!(loaded.exit_code(), saved.exit_code());
        assert_eq!(loaded.lines(), saved.lines());
        assert_eq!(loaded.duration().as_micros(), saved.duration().as_micros());
        assert_eq!(
            loaded.used_alternate_screen(),
            saved.used_alternate_screen()
        );
        let drift = saved.started_at().duration_since(loaded.started_at());
        assert!(drift.unwrap() < Duration::from_micros(1));
    }
    assert_eq!(loaded[0].command(), Some("echo %;\n\té"));
    archive.clear().unwrap();
    assert!(archive.load().unwrap().is_empty());
}

#[test]
fn drops_the_oldest_when_the_file_is_full() {
    let directory = Directory::new("full");
    let retention = Retention {
        max_bytes: 2000,
        ..FOREVER
    };
    let archive = directory.open(retention);
    for number in 0..60 {
        assert!(
            archive
                .append(&block(&format!("c{number}"), "saída\r\n", "0"))
                .unwrap()
        );
        assert!(fs::metadata(directory.file()).unwrap().len() <= 2000);
    }
    let blocks = archive.load().unwrap();
    let expected: Vec<_> = (60 - blocks.len()..60)
        .map(|number| format!("c{number}"))
        .collect();
    assert_eq!(commands(&blocks), expected);
    assert!(blocks.len() > 10);

    let huge = block("grande", &"x\r\n".repeat(1000), "0");
    assert!(!archive.append(&huge).unwrap());
    assert_eq!(archive.load().unwrap().len(), blocks.len());

    // Abrir com um limite menor já reduz o arquivo.
    directory.open(Retention {
        max_bytes: 300,
        ..FOREVER
    });
    assert!(fs::metadata(directory.file()).unwrap().len() <= 300);
}

#[test]
fn drops_what_is_too_old() {
    let directory = Directory::new("old");
    let archive = directory.open(FOREVER);
    archive.append(&block("velho", "", "0")).unwrap();
    thread::sleep(Duration::from_millis(400));
    let short = Retention {
        max_age: Duration::from_millis(300),
        ..FOREVER
    };
    let archive = BlockArchive::open(directory.file(), short).unwrap();
    assert_eq!(fs::metadata(directory.file()).unwrap().len(), 0);

    archive.append(&block("antes", "", "0")).unwrap();
    thread::sleep(Duration::from_millis(400));
    assert!(archive.load().unwrap().is_empty());
    // O que expirou sai do disco na gravação seguinte.
    archive.append(&block("depois", "", "0")).unwrap();
    let content = fs::read_to_string(directory.file()).unwrap();
    assert!(content.contains("depois") && !content.contains("antes"));
}

#[test]
fn ignores_damaged_records() {
    let directory = Directory::new("damaged");
    let archive = directory.open(FOREVER);
    let append = |bytes: &[u8]| {
        let mut file = fs::OpenOptions::new()
            .append(true)
            .open(directory.file())
            .unwrap();
        file.write_all(bytes).unwrap();
    };
    append(b"lixo\x1b]rats-block;1;x;1;;;c\x1b\\a\r\n\x1b]rats-block-end\x1b\\");
    append(b"\x1b]rats-block;1;99999999999999999999;1;;;c\x1b\\\x1b]rats-block-end\x1b\\");
    append(b"\x1b]rats-block;1;18446744073709551615;18446744073709551615;9;;c\x1b\\\x1b]rats-block-end\x1b\\");
    archive.append(&block("um", "a\r\n", "0")).unwrap();
    // Uma gravação interrompida no meio.
    let whole = fs::read(directory.file()).unwrap();
    append(&whole[whole.len() - 40..whole.len() - 20]);
    append(b"\x1b]rats-block;1;12;3");
    archive.append(&block("dois", "b\r\n", "0")).unwrap();
    let blocks = archive.load().unwrap();
    let commands = commands(&blocks);
    assert!(commands.ends_with(&["um", "dois"]), "{commands:?}");
    assert_eq!(blocks.last().unwrap().text(), "b");
}

#[test]
fn several_writers_share_a_file() {
    let directory = Directory::new("shared");
    thread::scope(|scope| {
        for writer in 0..4 {
            let archive = directory.open(FOREVER);
            scope.spawn(move || {
                for number in 0..20 {
                    let block = block(&format!("{writer}-{number}"), "ok\r\n", "0");
                    assert!(archive.append(&block).unwrap());
                }
            });
        }
    });
    let blocks = directory.open(FOREVER).load().unwrap();
    assert_eq!(blocks.len(), 80);
    assert!(blocks.iter().all(|block| block.text() == "ok"));
}

#[cfg(unix)]
#[test]
fn only_the_user_can_read_the_files() {
    use std::os::unix::fs::PermissionsExt;

    let directory = Directory::new("private");
    fs::write(directory.file(), "").unwrap();
    fs::set_permissions(directory.file(), fs::Permissions::from_mode(0o644)).unwrap();
    let archive = directory.open(Retention {
        max_bytes: 200,
        ..FOREVER
    });
    for _ in 0..10 {
        archive.append(&block("c", "a\r\n", "0")).unwrap();
    }
    for entry in fs::read_dir(&directory.0).unwrap() {
        let mode = entry.unwrap().metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    assert!(!format!("{archive:?}").contains("blocos"));
}

fn output() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        3 => "[a-z ]{1,30}",
        2 => "[世é\u{301}🐀]{1,6}",
        2 => Just("\r\n".to_owned()),
        1 => Just("\x1b[K".to_owned()),
        1 => Just("\x1b[m".to_owned()),
        3 => (prop_oneof![0u8..10, 21u8..30, 40u8..48, 100u8..108], 0u8..=255)
            .prop_map(|(code, color)| format!("\x1b[{code};38;5;{color}m")),
        1 => (0u8..6, any::<[u8; 3]>())
            .prop_map(|(shape, [r, g, b])| format!("\x1b[4:{shape};58:2::{r}:{g}:{b};53m")),
    ];
    vec(piece, 0..25).prop_map(|pieces| pieces.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// O texto e os estilos voltam iguais, qualquer que seja a saída.
    #[test]
    fn the_output_survives_the_file(output in output(), case in any::<u64>()) {
        let directory = Directory::new(&format!("roundtrip-{case}"));
        let archive = directory.open(FOREVER);
        let block = block("c", &output, "0");
        archive.append(&block).unwrap();
        let loaded = archive.load().unwrap();
        prop_assert_eq!(loaded[0].lines(), block.lines());
    }

    /// Um arquivo qualquer nunca derruba a leitura.
    #[test]
    fn any_content_can_be_read(content in vec(any::<u8>(), 0..200), case in any::<u64>()) {
        let directory = Directory::new(&format!("any-{case}"));
        let mut bytes = b"\x1b]rats-block;1;5;5;;;x\x1b\\".to_vec();
        bytes.extend(content);
        bytes.extend(b"\x1b]rats-block-end\x1b\\");
        fs::write(directory.file(), bytes).unwrap();
        directory.open(FOREVER).load().unwrap();
    }
}
