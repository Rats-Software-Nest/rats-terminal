//! Sessões sem programa, em qualquer sistema, e com programas reais, no Linux.

use std::{
    sync::mpsc::{RecvTimeoutError, TryRecvError},
    thread,
    time::Duration,
};

use rats_input::{Chord, Event, Key, KeyState, Modifiers};
use rats_terminal::emulator::{
    TerminalConfig, TerminalError, TerminalEvent, TerminalSession, TerminalSize, TerminalSnapshot,
    session::{TerminalEvents, Transport},
};

fn config(columns: u16, rows: u16) -> TerminalConfig {
    TerminalConfig::new(TerminalSize::new(columns, rows).unwrap())
}

fn detached(columns: u16, rows: u16) -> (TerminalSession, Transport, TerminalEvents) {
    let (mut session, transport) = TerminalSession::detached(config(columns, rows)).unwrap();
    let events = session.take_events().unwrap();
    assert!(session.take_events().is_none());
    (session, transport, events)
}

fn lines(snapshot: &TerminalSnapshot) -> Vec<String> {
    snapshot.rows().iter().map(|row| row.text()).collect()
}

/// Eventos prontos, em uma forma comparável.
fn pending(events: &TerminalEvents) -> Vec<String> {
    let mut found = Vec::new();
    while let Ok(event) = events.try_recv() {
        found.push(format!("{event:?}"));
    }
    found
}

const UP: Event = Event::Key(
    Chord {
        key: Key::Up,
        modifiers: Modifiers {
            shift: false,
            control: false,
            alt: false,
            super_key: false,
        },
    },
    KeyState::Press,
);

#[test]
fn works_without_a_program() {
    let (session, mut transport, events) = detached(20, 2);
    assert!(matches!(events.try_recv(), Err(TryRecvError::Empty)));

    transport.output.feed(b"ol\xc3");
    transport.output.feed(b"\xa1\x1b[6n");
    assert_eq!(lines(&session.snapshot()), ["olá", ""]);
    assert_eq!(transport.input.take(), b"\x1b[1;4R");

    // A entrada segue os modos do programa e a ordem das respostas.
    session.send(&UP).unwrap();
    transport.output.feed(b"\x1b[?1h\x1b[5n");
    session.send(&UP).unwrap();
    session.write(b"x").unwrap();
    session
        .send(&Event::Resize {
            columns: 10,
            rows: 5,
        })
        .unwrap();
    assert_eq!(transport.input.recv().unwrap(), b"\x1b[A\x1b[0n\x1bOAx");
    assert_eq!(transport.input.take(), b"");
}

#[test]
fn sessions_are_isolated() {
    let (first, mut a, first_events) = detached(10, 2);
    let (second, mut b, second_events) = detached(10, 2);
    assert_ne!(first.id(), second.id());
    a.output.feed(b"\x1b[31;1mum\x1b[?2004h\x1b]0;t1\x07\x1b[");
    b.output.feed(b"4mdois");
    assert_eq!(lines(&first.snapshot()), ["um", ""]);
    assert_eq!(lines(&second.snapshot()), ["4mdois", ""]);
    assert!(first.snapshot().modes().bracketed_paste);
    assert!(!second.snapshot().modes().bracketed_paste);
    assert_eq!(second.snapshot().title(), "");
    first.write(b"1").unwrap();
    assert_eq!(b.input.take(), b"");
    drop((first, a));
    assert_eq!(pending(&first_events).len(), 2);
    assert_eq!(pending(&second_events), ["Changed"]);
    b.output.feed(b"!");
    assert_eq!(lines(&second.snapshot()), ["4mdois!", ""]);
}

#[test]
fn events_are_batched_and_end() {
    let (session, mut transport, mut events) = detached(20, 2);
    for number in 0..1000 {
        transport.output.feed(b"x\x07");
        let title = format!("\x1b]2;t\x01\u{85}{number}\x1b\\");
        transport.output.feed(title.as_bytes());
    }
    // Só o ícone, o clipboard e o diretório não são títulos.
    transport
        .output
        .feed(b"\x1b]1;i\x07\x1b]52;c;eA==\x07\x1b]7;file:///\x07");
    assert_eq!(pending(&events), ["Title(\"t999\")", "Bell", "Changed"]);
    assert_eq!(session.snapshot().title(), "t999");

    let long = format!("\x1b]0;{}\x07", "ç".repeat(5000));
    transport.output.feed(long.as_bytes());
    assert_eq!(session.snapshot().title().chars().count(), 1024);
    transport.output.feed(b"\x1b]0;\x07");
    assert_eq!(pending(&events), ["Title(\"\")", "Changed"]);

    let timeout = Duration::from_millis(1);
    assert!(matches!(
        events.recv_timeout(timeout),
        Err(RecvTimeoutError::Timeout)
    ));
    // Quem está esperando percebe o fim.
    let waiting = thread::spawn(move || events.next().is_none());
    drop(transport.output);
    assert!(waiting.join().unwrap());
    // O que já estava na tela continua disponível.
    assert_eq!(lines(&session.snapshot())[0].len(), 20);
}

#[test]
fn dropping_the_session_ends_both_sides() {
    let (session, mut transport, events) = detached(20, 2);
    transport.output.feed(b"x");
    let mut input = transport.input;
    let reading = thread::spawn(move || input.recv());
    drop(session);
    assert_eq!(reading.join().unwrap(), None);
    assert!(matches!(events.recv(), Ok(TerminalEvent::Changed)));
    assert!(events.recv().is_err());
    // Não há mais ninguém olhando, mas continuar não é um erro.
    transport.output.feed(b"y\x1b[6n");
}

#[test]
fn snapshots_do_not_change() {
    let (session, mut transport, events) = detached(10, 2);
    transport.output.feed(b"antes");
    let before = session.snapshot();
    assert_eq!(before.revision(), session.snapshot().revision());
    transport.output.feed(b"\rdepois\x1b[?25l");
    session.resize(TerminalSize::new(4, 3).unwrap()).unwrap();
    assert_eq!(lines(&before), ["antes", ""]);
    assert_eq!((before.columns(), before.cursor().unwrap().column), (10, 5));
    let after = session.snapshot();
    assert!(after.revision() > before.revision());
    assert_eq!(lines(&after), ["depo", "is", ""]);
    assert!(!after.cursor().unwrap().visible);

    // Um tamanho recusado não muda nada.
    pending(&events);
    let huge = TerminalSize::new(u16::MAX, u16::MAX).unwrap();
    assert!(matches!(
        session.resize(huge),
        Err(TerminalError::ScreenTooLarge)
    ));
    assert_eq!(session.snapshot().revision(), after.revision());
    assert_eq!(pending(&events), [""; 0]);
    let config = TerminalConfig::new(huge);
    assert!(TerminalSession::detached(config).is_err());
}

#[test]
fn the_view_stays_on_the_same_lines() {
    let (session, mut transport, events) = detached(10, 2);
    transport.output.feed(b"1\r\n2\r\n3\r\n4\r\n5");
    pending(&events);
    session.scroll(1);
    let view = session.snapshot();
    assert_eq!(lines(&view), ["3", "4"]);
    assert_eq!((view.history_len(), view.scroll_offset()), (3, 1));
    assert_eq!(view.cursor(), None);
    assert!(view.rows().iter().all(|row| row.cells().len() == 10));
    assert_eq!(pending(&events), ["Changed"]);

    transport.output.feed(b"\r\n6\r\n7");
    let view = session.snapshot();
    assert_eq!(
        (lines(&view), view.scroll_offset()),
        (vec!["3".into(), "4".into()], 3)
    );

    // Os limites são respeitados, e nada muda além deles.
    session.scroll(isize::MAX);
    assert_eq!(lines(&session.snapshot()), ["1", "2"]);
    pending(&events);
    session.scroll(1);
    assert_eq!(pending(&events), [""; 0]);
    session.scroll(-4);
    let view = session.snapshot();
    assert_eq!(lines(&view), ["5", "6"]);
    session.scroll(-1);
    assert_eq!(session.snapshot().cursor().unwrap().row, 1);
    session.scroll(isize::MIN);
    session.scroll_to_end();
    assert_eq!(lines(&session.snapshot()), ["6", "7"]);

    // Um cursor ainda visível desce junto com as linhas.
    transport.output.feed(b"\x1b[H");
    session.scroll(1);
    assert_eq!(session.snapshot().cursor().unwrap().row, 1);

    // A tela alternativa não rola, e a visão anterior volta com a principal.
    transport.output.feed(b"\x1b[?1049hvim");
    session.scroll(1);
    let view = session.snapshot();
    assert_eq!((view.history_len(), view.scroll_offset()), (0, 0));
    transport.output.feed(b"\x1b[?1049l");
    assert_eq!(session.snapshot().scroll_offset(), 1);
    transport.output.feed(b"\x1b[3J");
    assert_eq!(session.snapshot().scroll_offset(), 0);
}

#[test]
fn history_can_be_limited_or_disabled() {
    let mut small = config(10, 1);
    small.history_lines = 2;
    let (session, mut transport) = TerminalSession::detached(small).unwrap();
    transport.output.feed(b"1\r\n2\r\n3\r\n4");
    session.scroll(9);
    assert_eq!(lines(&session.snapshot()), ["2"]);
    // As linhas que o usuário via foram descartadas: a visão fica nas mais antigas.
    transport.output.feed(b"\r\n5\r\n6");
    assert_eq!(lines(&session.snapshot()), ["4"]);

    small.history_lines = 0;
    let (session, mut transport) = TerminalSession::detached(small).unwrap();
    transport.output.feed(b"1\r\n2");
    session.scroll(9);
    assert_eq!(lines(&session.snapshot()), ["2"]);
}

#[test]
fn pending_input_has_a_limit() {
    let (session, mut transport, _events) = detached(10, 2);
    let paste = vec![b'x'; TerminalSession::INPUT_LIMIT + 1];
    session.write(&paste).unwrap();
    assert!(matches!(session.write(b"y"), Err(TerminalError::InputFull)));
    // As respostas são descartadas antes de a fila encher.
    assert_eq!(transport.input.take(), paste);
    transport.output.feed(&b"\x1b[6n".repeat(100_000));
    session.write(b"y").unwrap();
    let input = transport.input.take();
    assert!(input.len() < 80 * 1024, "{}", input.len());
    assert!(input.ends_with(b"Ry"));

    drop(transport.input);
    assert!(matches!(session.write(b"y"), Err(TerminalError::Closed)));
    transport.output.feed(b"\x1b[6nfim");
    assert_eq!(lines(&session.snapshot())[0], "fim");
}

#[test]
fn errors_keep_their_cause() {
    use std::{error::Error, io};
    let cause = || io::Error::other("causa");
    for err in [
        TerminalError::Pty(cause()),
        TerminalError::Process(cause()),
        TerminalError::Thread(cause()),
    ] {
        assert!(!err.to_string().is_empty());
        assert_eq!(err.source().unwrap().to_string(), "causa");
    }
    for err in [
        TerminalError::ScreenTooLarge,
        TerminalError::InputFull,
        TerminalError::Closed,
    ] {
        assert!(!err.to_string().is_empty() && err.source().is_none());
    }
}

#[cfg(target_os = "linux")]
mod programs {
    use super::*;
    use std::{
        process::{Command, ExitStatus},
        time::Instant,
    };

    const TIMEOUT: Duration = Duration::from_secs(10);

    fn shell(script: &str) -> (TerminalSession, TerminalEvents) {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        let mut session = TerminalSession::spawn(command, config(40, 5)).unwrap();
        let events = session.take_events().unwrap();
        (session, events)
    }

    /// Espera a tela mostrar o texto.
    #[track_caller]
    fn expect(session: &TerminalSession, events: &TerminalEvents, text: &str) {
        let deadline = Instant::now() + TIMEOUT;
        while !lines(&session.snapshot()).join("\n").contains(text) {
            let left = deadline.saturating_duration_since(Instant::now());
            if let Err(err) = events.recv_timeout(left) {
                panic!("{text}: {err}\n{:?}", lines(&session.snapshot()));
            }
        }
    }

    #[track_caller]
    fn exit(events: &TerminalEvents) -> ExitStatus {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match events.recv_timeout(left) {
                Ok(TerminalEvent::Exited(status)) => return status,
                Ok(TerminalEvent::Failed(err)) => panic!("{err:?}"),
                Ok(_) => {}
                Err(err) => panic!("{err}"),
            }
        }
    }

    #[test]
    fn runs_a_program_to_the_end() {
        let (session, events) = shell("read x; echo \"[$x] $TERM $COLORTERM\"; exit 3");
        assert!(session.process_id().is_some());
        session.send(&Event::Text("olá".into())).unwrap();
        session.write(b"\r").unwrap();
        assert_eq!(exit(&events).code(), Some(3));
        // A saída do programa chega antes do aviso do fim.
        let screen = lines(&session.snapshot());
        assert_eq!(screen[..2], ["olá", "[olá] xterm-256color truecolor"]);
        assert!(events.recv_timeout(TIMEOUT).is_err());
        let status = session.terminate(Duration::ZERO).unwrap();
        assert_eq!(status.and_then(|status| status.code()), Some(3));

        let mut command = Command::new("/bin/sh");
        command.args(["-c", "echo $TERM"]).env("TERM", "vt100");
        let mut session = TerminalSession::spawn(command, config(40, 5)).unwrap();
        exit(&session.take_events().unwrap());
        assert_eq!(lines(&session.snapshot())[0], "vt100");
    }

    #[test]
    fn reports_a_program_that_does_not_start() {
        let result = TerminalSession::spawn(Command::new("/não/existe"), config(40, 5));
        assert!(matches!(result, Err(TerminalError::Process(_))));
    }

    #[test]
    fn the_program_sees_the_new_size() {
        let script = "trap 'stty size' WINCH; echo pronto; while :; do sleep 0.05; done";
        let (session, events) = shell(script);
        expect(&session, &events, "pronto");
        session.resize(TerminalSize::new(33, 7).unwrap()).unwrap();
        expect(&session, &events, "7 33");
        assert_eq!(session.snapshot().rows().len(), 7);
    }

    #[test]
    fn heavy_output_is_complete_and_does_not_block_the_application() {
        let (session, events) = shell("seq 1 300000");
        let mut slowest = Duration::ZERO;
        let mut snapshots = 0;
        let status = loop {
            let started = Instant::now();
            session.snapshot();
            session.scroll(1);
            slowest = slowest.max(started.elapsed());
            snapshots += 1;
            match events.try_recv() {
                Ok(TerminalEvent::Exited(status)) => break status,
                Err(TryRecvError::Disconnected) => panic!("fim sem aviso"),
                _ => {}
            }
        };
        assert!(status.success());
        assert!(snapshots > 10, "{snapshots}");
        // Folgado, porque a máquina pode estar ocupada.
        assert!(slowest < Duration::from_secs(2), "{slowest:?}");
        session.scroll_to_end();
        let snapshot = session.snapshot();
        assert_eq!(
            lines(&snapshot),
            ["299997", "299998", "299999", "300000", ""]
        );
        assert_eq!(snapshot.history_len(), 10_000);
        // As dez mil linhas do histórico estão na ordem e sem falhas.
        session.scroll(isize::MAX);
        for first in (289_997..299_990).step_by(5) {
            let expected: Vec<_> = (first..first + 5).map(|line| line.to_string()).collect();
            assert_eq!(lines(&session.snapshot()), expected);
            session.scroll(-5);
        }
    }

    #[test]
    fn background_processes_do_not_hide_the_end() {
        let (session, events) = shell("trap '' HUP; (sleep 0.6; echo tarde) & echo cedo");
        assert!(exit(&events).success());
        assert_eq!(lines(&session.snapshot())[0], "cedo");
        // A sessão continua até o último processo soltar o terminal.
        expect(&session, &events, "tarde");
        assert!(events.recv_timeout(TIMEOUT).is_err());

        let (session, events) = shell("trap '' HUP; (exec sleep 5) & echo cedo");
        exit(&events);
        let started = Instant::now();
        drop(session);
        assert!(started.elapsed() < Duration::from_secs(3));
        assert!(events.recv().is_err());
    }

    #[test]
    fn stubborn_programs_can_be_stopped() {
        let (session, events) = shell("trap '' HUP; echo pronto; while :; do sleep 0.05; done");
        expect(&session, &events, "pronto");
        let status = session.terminate(Duration::from_millis(100)).unwrap();
        assert!(!status.unwrap().success());
        assert_eq!(Some(exit(&events)), status);

        // Um programa que não lê a entrada não prende o descarte.
        let (session, events) = shell("stty raw; echo pronto; exec sleep 60");
        expect(&session, &events, "pronto");
        session.write(&vec![b'x'; 500_000]).unwrap();
        thread::sleep(Duration::from_millis(50));
        let started = Instant::now();
        drop(session);
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn sessions_run_side_by_side() {
        let sessions: Vec<_> = (0..8)
            .map(|number| shell(&format!("read x; echo \"{number}:$x\"")))
            .collect();
        for (number, (session, _)) in sessions.iter().enumerate().rev() {
            session.write(format!("m{number}\r").as_bytes()).unwrap();
        }
        for (number, (session, events)) in sessions.iter().enumerate() {
            assert!(exit(events).success());
            assert_eq!(lines(&session.snapshot())[1], format!("{number}:m{number}"));
        }
    }
}
