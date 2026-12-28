//! Um arquivo de blocos com qualquer conteúdo. O que for lido dele precisa
//! sobreviver a outra gravação.
#![no_main]

use std::{fs, time::Duration};

use libfuzzer_sys::fuzz_target;
use rats_terminal::emulator::{Block, BlockArchive, Retention};

fuzz_target!(|data: &[u8]| {
    let folder = std::env::temp_dir().join(format!("rats-terminal-fuzz-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let retention = Retention {
        max_bytes: u64::MAX,
        max_age: Duration::MAX,
    };
    fs::write(folder.join("entrada"), data).unwrap();
    let archive = BlockArchive::open(folder.join("entrada"), retention).unwrap();
    let blocks = archive.load().unwrap();

    let copy = BlockArchive::open(folder.join("saida"), retention).unwrap();
    copy.clear().unwrap();
    for block in &blocks {
        assert!(copy.append(block).unwrap());
    }
    let texts = |blocks: &[Block]| blocks.iter().map(Block::text).collect::<Vec<_>>();
    assert_eq!(texts(&copy.load().unwrap()), texts(&blocks));
});
