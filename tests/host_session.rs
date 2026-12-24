use std::{
    env, io,
    process::{Command, Stdio},
};

use rats_terminal::{Session, truecolor};

const SCENARIO: &str = "RATS_TERMINAL_TEST_SCENARIO";

fn child() -> Command {
    let mut command = Command::new(env::current_exe().unwrap());
    command.args(["--exact", "subprocess", "--ignored", "--nocapture"]);
    command
}

#[test]
fn session_rejects_noninteractive_stdio() {
    let output = child()
        .env(SCENARIO, "no-tty")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("session-rejected"));
}

#[test]
fn truecolor_requires_an_exact_colorterm_value() {
    for (value, expected) in [
        (None, false),
        (Some("truecolor"), true),
        (Some("24bit"), true),
        (Some("TRUECOLOR"), false),
        (Some("TrueColor"), false),
        (Some("24BIT"), false),
        (Some("truecolor "), false),
        (Some("256color"), false),
        (Some(""), false),
    ] {
        let mut command = child();
        command.env(SCENARIO, "truecolor").env_remove("COLORTERM");
        if let Some(value) = value {
            command.env("COLORTERM", value);
        }
        let output = command.output().unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(
            String::from_utf8_lossy(&output.stdout).contains(&format!("truecolor={expected}")),
            "COLORTERM={value:?}: {output:?}"
        );
    }
}

#[test]
#[ignore = "executado em subprocesso com ambiente e descritores próprios"]
fn subprocess() {
    let Ok(scenario) = env::var(SCENARIO) else {
        return;
    };
    match scenario.as_str() {
        "no-tty" => {
            let error = Session::open().err().expect("sessão sem TTY");
            assert_eq!(error.kind(), io::ErrorKind::NotConnected);
            eprintln!("session-rejected");
        }
        "truecolor" => println!("truecolor={}", truecolor()),
        #[cfg(target_os = "linux")]
        _ => linux::run_scenario(&scenario),
        #[cfg(not(target_os = "linux"))]
        _ => panic!("cenário desconhecido {scenario}"),
    }
}

#[cfg(target_os = "linux")]
#[path = "support/collector.rs"]
mod collector;
#[cfg(target_os = "linux")]
#[path = "support/pty.rs"]
mod linux;
