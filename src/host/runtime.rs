//! Ciclo do rats-runtime sobre uma sessão do terminal hospedeiro.

use super::{
    clipboard::Osc52,
    diagnostics::{HOST, error_kind},
    events::{Input, poll_input},
    session::Session,
};
use rats_input::Event;
use rats_runtime::{Runtime, View};
use std::{io, time::Instant};

/// Contadores agregados. Registrar cada evento custaria caro e exporia a digitação.
#[derive(Default)]
struct Activity {
    inputs: u64,
    resizes: u64,
}

/// Executa a mesma aplicação Ratatui em um terminal interativo.
///
/// Um caractere digitado gera [`Event::Key`] e depois [`Event::Text`], com a
/// caixa original. Atalhos com Control, Alt ou Super geram só a tecla. Pedidos
/// de cópia vão ao terminal por OSC 52, e pedidos de leitura voltam como
/// [`Event::ClipboardError`].
pub fn run<A: View<M>, M>(mut runtime: Runtime<A, M>) -> io::Result<()> {
    let mut session = Session::open()?;
    let session_id = session.id();
    let span = tracing::info_span!(target: HOST, "host.run", session_id);
    let _entered = span.enter();
    let started = Instant::now();
    let mut activity = Activity::default();
    let result = drive(&mut runtime, &mut session, &mut activity);
    let duration_ms = started.elapsed().as_millis() as u64;
    match result {
        Ok(()) => {
            tracing::debug!(
                target: HOST,
                event = "host.runtime.stopped",
                component = "runtime",
                session_id,
                duration_ms,
                inputs = activity.inputs,
                resizes = activity.resizes,
                "ciclo da aplicação encerrado"
            );
            session.close()
        }
        Err((stage, err)) => {
            tracing::error!(
                target: HOST,
                event = "host.runtime.failed",
                component = "runtime",
                session_id,
                duration_ms,
                inputs = activity.inputs,
                resizes = activity.resizes,
                stage,
                error_kind = error_kind(&err),
                error_code = err.raw_os_error(),
                recoverable = false,
                "ciclo da aplicação interrompido por erro de terminal"
            );
            Err(err)
        }
    }
}

fn drive<A: View<M>, M>(
    runtime: &mut Runtime<A, M>,
    session: &mut Session,
    activity: &mut Activity,
) -> Result<(), (&'static str, io::Error)> {
    while !runtime.exiting() {
        runtime.advance(Instant::now());
        // Antes do desenho, para uma falha já aparecer no próximo quadro.
        runtime.service_clipboard(&mut Osc52(session.terminal().backend_mut()));
        runtime
            .draw(session.terminal())
            .map_err(|err| ("draw", err))?;
        if runtime.exiting() {
            break;
        }
        if let Some(Input { event, text }) =
            poll_input(runtime.wait_time()).map_err(|err| ("poll", err))?
        {
            activity.inputs += 1;
            if matches!(event, Event::Resize { .. }) {
                activity.resizes += 1;
                runtime.invalidate();
            }
            runtime.dispatch(rats_runtime::Event::Input(event));
            if let Some(text) = text {
                runtime.dispatch(rats_runtime::Event::Input(text));
            }
        }
    }
    Ok(())
}
