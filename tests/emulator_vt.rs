//! O parser é comparado consigo mesmo, com a entrada dividida, e com o crate
//! `vte`, usado só como oráculo (D03.1).

use std::{fs, path::Path};

use proptest::{collection::vec, prelude::*, sample::select, string::string_regex};
use rats_terminal::emulator::vt::{Discarded, Event, OSC_LIMIT, Params, Parser, Sequence};

/// Evento sem empréstimo, com texto e dados contíguos reunidos.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Owned {
    Text(String),
    Control(u8),
    Escape(Header),
    Csi(Header),
    Osc(String),
    DcsStart(Header),
    DcsData(String),
    DcsEnd { complete: bool },
}
use Owned::*;

/// Cabeçalho escrito como na sequência, com um parâmetro por item.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Header(String, Vec<Vec<u16>>);

fn header(sequence: Sequence<'_>) -> Header {
    let marks = sequence.private.iter().chain(sequence.intermediates);
    let mut name: String = marks.map(|&byte| byte as char).collect();
    name.push(sequence.final_byte.into());
    Header(name, sequence.params.iter().map(<[_]>::to_vec).collect())
}

fn head(name: &str, params: &[&[u16]]) -> Header {
    Header(
        name.into(),
        params.iter().map(|group| group.to_vec()).collect(),
    )
}

fn raw(bytes: &[u8]) -> String {
    bytes.escape_ascii().to_string()
}

fn push(events: &mut Vec<Owned>, event: Owned) {
    match (events.last_mut(), event) {
        (Some(Text(last)), Text(more)) | (Some(DcsData(last)), DcsData(more)) => {
            last.push_str(&more);
        }
        (_, event) => events.push(event),
    }
}

fn parse_with(parser: &mut Parser, bytes: &[u8], events: &mut Vec<Owned>) {
    parser.advance(bytes, |event| {
        let event = match event {
            Event::Text(text) => {
                assert!(!text.is_empty());
                assert!(!text.contains(char::is_control), "{text:?}");
                Text(text.into())
            }
            Event::Control(byte) => Control(byte),
            Event::Escape(sequence) => Escape(header(sequence)),
            Event::Csi(sequence) => Csi(header(sequence)),
            Event::Osc(data) => Osc(raw(data)),
            Event::DcsStart(sequence) => DcsStart(header(sequence)),
            Event::DcsData(data) => DcsData(raw(data)),
            Event::DcsEnd { complete } => DcsEnd { complete },
            event => panic!("evento sem teste: {event:?}"),
        };
        push(events, event);
    });
}

fn parse_chunks<'a>(chunks: impl IntoIterator<Item = &'a [u8]>) -> (Vec<Owned>, Discarded) {
    let mut parser = Parser::new();
    let mut events = Vec::new();
    for chunk in chunks {
        parse_with(&mut parser, chunk, &mut events);
    }
    (events, parser.discarded())
}

fn parse(bytes: &[u8]) -> Vec<Owned> {
    parse_chunks([bytes]).0
}

fn text(value: &str) -> Owned {
    Text(value.into())
}

#[test]
fn separates_text_and_controls() {
    assert_eq!(
        parse("Ação 🐀\r\n\x7f世界".as_bytes()),
        [
            text("Ação 🐀"),
            Control(b'\r'),
            Control(b'\n'),
            text("世界")
        ]
    );
    // NEL e CSI de 8 bits, codificados em UTF-8, são só controles.
    assert_eq!(
        parse("a\u{85}\u{9b}1mé".as_bytes()),
        [text("a"), Control(0x85), Control(0x9b), text("1mé")]
    );
}

#[test]
fn replaces_invalid_utf8_like_the_standard_library() {
    let cases: [&[u8]; 6] = [
        b"\xff\xfe",
        b"\xc3(",
        b"\xe4\xb8\xe4\xb8\x96",
        b"\xed\xa0\x80",
        b"\xf0\x9f\x90 \x80",
        b"\xc0\xafx",
    ];
    for bytes in cases {
        let expected = String::from_utf8_lossy(bytes).into_owned();
        assert_eq!(parse(bytes), [Text(expected)], "{bytes:?}");
    }
    // Um controle interrompe o caractere, e a sequência seguinte é preservada.
    assert_eq!(
        parse(b"\xe4\xb8\x1b[m"),
        [text("\u{fffd}"), Csi(head("m", &[]))]
    );
}

#[test]
fn reads_sequence_headers() {
    for (bytes, expected) in [
        ("\x1b7", Escape(head("7", &[]))),
        ("\x1b(0", Escape(head("(0", &[]))),
        ("\x1b\\", Escape(head("\\", &[]))),
        ("\x1b[H", Csi(head("H", &[]))),
        ("\x1b[;5H", Csi(head("H", &[&[0], &[5]]))),
        ("\x1b[5;H", Csi(head("H", &[&[5], &[0]]))),
        ("\x1b[?1;1049h", Csi(head("?h", &[&[1], &[1049]]))),
        ("\x1b[>4;2m", Csi(head(">m", &[&[4], &[2]]))),
        ("\x1b[3 q", Csi(head(" q", &[&[3]]))),
        ("\x1b[?2026$p", Csi(head("?$p", &[&[2026]]))),
        (
            "\x1b[4:3;38:2::1:2:3m",
            Csi(head("m", &[&[4, 3], &[38, 2, 0, 1, 2, 3]])),
        ),
        ("\x1b[99999999999m", Csi(head("m", &[&[u16::MAX]]))),
    ] {
        assert_eq!(parse(bytes.as_bytes()), [expected], "{bytes:?}");
    }
}

#[test]
fn reads_strings_with_both_terminators() {
    let osc = |data: &str| Osc(data.into());
    assert_eq!(
        parse(b"\x1b]0;t\xc3\xadtulo\x07a\x1b]133;A\x1b\\b\x1b]\x07"),
        [
            osc("0;t\\xc3\\xadtulo"),
            text("a"),
            osc("133;A"),
            text("b"),
            osc("")
        ]
    );
    // BEL faz parte dos dados de DCS.
    assert_eq!(
        parse(b"\x1bP1;2$rab\x07c\x1b\\d"),
        [
            DcsStart(head("$r", &[&[1], &[2]])),
            DcsData("ab\\x07c".into()),
            DcsEnd { complete: true },
            text("d")
        ]
    );
    assert_eq!(
        parse(b"\x1b_Gi=1\x07;x\x1b\\\x1b^y\x1b\\\x1bXz\x1b\\d"),
        [text("d")]
    );
}

#[test]
fn recovers_from_interrupted_sequences() {
    let red = || Csi(head("m", &[&[31]]));
    for (bytes, expected, malformed) in [
        // Controles valem no meio de uma sequência CSI.
        ("\x1b[3\n1m", vec![Control(b'\n'), red()], 0),
        ("\x1b[3\x18x", vec![Control(0x18), text("x")], 0),
        ("\x1b[3\x1b[31m", vec![red()], 1),
        ("\x1b[3é", vec![text("é")], 1),
        ("\x1b]0;x\x1b[31m", vec![red()], 1),
        ("\x1b]0;x\x1ay", vec![Control(0x1a), text("y")], 0),
        ("\x1b_x\x1b[31m", vec![red()], 1),
        (
            "\x1bPqx\x1b[31m",
            vec![
                DcsStart(head("q", &[])),
                DcsData("x".into()),
                DcsEnd { complete: false },
                red(),
            ],
            1,
        ),
        (
            "\x1bPq\x18",
            vec![
                DcsStart(head("q", &[])),
                DcsEnd { complete: false },
                Control(0x18),
            ],
            0,
        ),
        // Fora da gramática: nada é emitido até o byte final.
        ("\x1b[1?2mx", vec![text("x")], 1),
        ("\x1b[1$2mx", vec![text("x")], 1),
        ("\x1bP1?2qdados\x1b\\x", vec![text("x")], 1),
    ] {
        let (events, discarded) = parse_chunks([bytes.as_bytes()]);
        assert_eq!(events, expected, "{bytes:?}");
        assert_eq!(discarded.malformed, malformed, "{bytes:?}");
    }
}

#[test]
fn enforces_limits_and_continues() {
    let osc = |len: usize, end: &str| format!("\x1b]{}{end}x", "a".repeat(len)).into_bytes();
    let params = |count: usize| format!("\x1b[{}mx", vec!["1"; count].join(";")).into_bytes();

    let (events, discarded) = parse_chunks([&osc(OSC_LIMIT, "\x07")[..]]);
    assert_eq!(events, [Osc("a".repeat(OSC_LIMIT)), text("x")]);
    assert_eq!(discarded.oversized, 0);
    let (events, _) = parse_chunks([&params(Params::LIMIT)[..]]);
    assert_eq!(events.len(), 2);

    for bytes in [
        osc(OSC_LIMIT + 1, "\x07"),
        osc(OSC_LIMIT + 1, "\x1b\\"),
        params(Params::LIMIT + 1),
        b"\x1b[ !\"px".to_vec(),
        b"\x1b !\"px".to_vec(),
    ] {
        for size in [bytes.len(), 7] {
            let (events, discarded) = parse_chunks(bytes.chunks(size));
            assert_eq!(events, [text("x")]);
            assert_eq!(discarded.oversized, 1);
        }
    }
}

fn fixtures() -> Vec<(String, Vec<u8>)> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/vt");
    let mut files: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "bin"))
        .map(|path| {
            let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
            (name, fs::read(path).unwrap())
        })
        .collect();
    files.sort();
    assert!(!files.is_empty());
    files
}

#[test]
fn fixtures_match_their_snapshots_wherever_they_are_split() {
    for (name, bytes) in fixtures() {
        let whole = parse_chunks([&bytes[..]]);
        let lines: Vec<_> = whole.0.iter().map(|event| format!("{event:?}")).collect();
        insta::assert_snapshot!(name.clone(), lines.join("\n"));
        for split in 0..=bytes.len() {
            let (start, end) = bytes.split_at(split);
            assert_eq!(parse_chunks([start, end]), whole, "{name} em {split}");
        }
        assert_eq!(parse_chunks(bytes.chunks(1)), whole, "{name}");
    }
}

/// Traduz os eventos do `vte` para a mesma forma.
#[derive(Default)]
struct Oracle(Vec<Owned>);

impl Oracle {
    fn header(params: &vte::Params, intermediates: &[u8], last: char) -> Header {
        let name: Vec<u8> = intermediates.iter().copied().chain([last as u8]).collect();
        Header(
            String::from_utf8(name).unwrap(),
            params.iter().map(<[_]>::to_vec).collect(),
        )
    }
}

impl vte::Perform for Oracle {
    fn print(&mut self, ch: char) {
        push(&mut self.0, Text(ch.into()));
    }

    fn execute(&mut self, byte: u8) {
        self.0.push(Control(byte));
    }

    fn hook(&mut self, params: &vte::Params, intermediates: &[u8], _: bool, last: char) {
        self.0
            .push(DcsStart(Self::header(params, intermediates, last)));
    }

    fn put(&mut self, byte: u8) {
        push(&mut self.0, DcsData(raw(&[byte])));
    }

    fn unhook(&mut self) {
        self.0.push(DcsEnd { complete: true });
    }

    fn osc_dispatch(&mut self, params: &[&[u8]], _: bool) {
        self.0.push(Osc(raw(&params.join(&b';'))));
    }

    fn csi_dispatch(&mut self, params: &vte::Params, intermediates: &[u8], _: bool, last: char) {
        self.0.push(Csi(Self::header(params, intermediates, last)));
    }

    fn esc_dispatch(&mut self, intermediates: &[u8], _: bool, byte: u8) {
        // O `vte` também entrega o terminador das strings.
        if byte != b'\\' {
            let params = vte::Params::default();
            self.0
                .push(Escape(Self::header(&params, intermediates, byte.into())));
        }
    }
}

fn oracle(bytes: &[u8]) -> Vec<Owned> {
    let mut oracle = Oracle::default();
    vte::Parser::new().advance(&mut oracle, bytes);
    oracle.0
}

/// O `vte` representa a ausência de parâmetros como um zero.
fn like_oracle(mut events: Vec<Owned>) -> Vec<Owned> {
    for event in &mut events {
        if let Csi(Header(_, params)) | DcsStart(Header(_, params)) = event
            && params.is_empty()
        {
            params.push(vec![0]);
        }
    }
    events
}

#[test]
fn real_programs_match_the_oracle() {
    for (name, bytes) in fixtures() {
        // Este reúne casos em que a diferença é intencional.
        if name != "protocolos" {
            assert_eq!(like_oracle(parse(&bytes)), oracle(&bytes), "{name}");
        }
    }
}

/// Uma sequência bem formada, dentro dos limites dos dois parsers.
fn well_formed() -> impl Strategy<Value = Vec<u8>> {
    let params = "([0-9]{0,6}([;:][0-9]{0,6}){0,12})?";
    prop_oneof![
        "[^\\p{Cc}]{1,8}",
        select(vec!["\r", "\n", "\t", "\x08", "\x07", "\x0e"]).prop_map(String::from),
        "\x1b[ -/]{0,2}[0-9=>A-OQ-WYZa-z]",
        string_regex(&format!("\x1b\\[[<-?]?{params}[ -/]{{0,1}}[@-~]")).unwrap(),
        "\x1b\\][0-9]{1,3};[ -~é世]{0,20}(\x07|\x1b\\\\)"
            .prop_filter("o vte limita os campos", |osc| osc.matches(';').count()
                < 15),
        string_regex(&format!(
            "\x1bP[<-?]?{params}[ -/]{{0,1}}[@-~][ -~]{{0,20}}\x1b\\\\"
        ))
        .unwrap(),
    ]
    .prop_map(String::into_bytes)
}

/// Bytes que exercitam as transições, inclusive as inválidas.
fn hostile() -> impl Strategy<Value = Vec<u8>> {
    let special =
        b"\x1b\x1b\x1b[]P_X^\\\x07\x18\x1a\n;:?>019 $m\x7f\x80\x9b\xc2\xc3\xe4\xb8\xf0\x9f\xff";
    let byte = prop_oneof![4 => select(special.to_vec()), 1 => any::<u8>()];
    prop_oneof![vec(byte, 1..24), well_formed()]
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::with_cases(2000) })]

    #[test]
    fn splitting_the_input_never_changes_the_result(
        parts in vec(hostile(), 0..12),
        cuts in vec(any::<prop::sample::Index>(), 0..8),
    ) {
        let bytes = parts.concat();
        let whole = parse_chunks([&bytes[..]]);
        let mut cuts: Vec<_> = cuts.iter().map(|cut| cut.index(bytes.len() + 1)).collect();
        cuts.extend([0, bytes.len()]);
        cuts.sort_unstable();
        let chunks = cuts.windows(2).map(|pair| &bytes[pair[0]..pair[1]]);
        prop_assert_eq!(parse_chunks(chunks), whole.clone());
        prop_assert_eq!(parse_chunks(bytes.chunks(1)), whole);
    }

    #[test]
    fn well_formed_input_matches_the_oracle(parts in vec(well_formed(), 0..12)) {
        let bytes = parts.concat();
        let (events, discarded) = parse_chunks([&bytes[..]]);
        prop_assert_eq!(discarded, Discarded::default());
        prop_assert_eq!(like_oracle(events), oracle(&bytes));
    }

    #[test]
    fn any_input_leaves_the_parser_recoverable(bytes in vec(any::<u8>(), 0..200)) {
        let mut parser = Parser::new();
        parse_with(&mut parser, &bytes, &mut Vec::new());
        let mut events = Vec::new();
        // CAN encerra qualquer estado.
        parse_with(&mut parser, b"\x18ok\x1b[31m", &mut events);
        prop_assert!(events.ends_with(&[
            Control(0x18),
            text("ok"),
            Csi(head("m", &[&[31]])),
        ]));
    }
}
