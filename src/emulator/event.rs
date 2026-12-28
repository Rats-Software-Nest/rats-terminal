//! Notificações de uma sessão.

use std::process::ExitStatus;

use super::TerminalError;

/// O que mudou em uma sessão desde a última notificação.
///
/// Avisos repetidos são reunidos em um só, então a fila não cresce quando a
/// aplicação demora. O estado atual está sempre no snapshot.
#[derive(Debug)]
#[non_exhaustive]
pub enum TerminalEvent {
    /// Conteúdo, cursor, modos ou posição da visão. Hora de pedir um snapshot.
    Changed,
    /// O programa mudou o título, que pode ser vazio. O texto não é confiável:
    /// não o interprete nem o use para identificar o programa.
    Title(String),
    /// Um comando terminou e virou um [`Block`](super::Block), ou os blocos foram
    /// apagados. A lista está em
    /// [`TerminalSession::blocks`](super::TerminalSession::blocks).
    Blocks,
    /// O programa pediu a atenção do usuário.
    Bell,
    /// Falhou a leitura da saída ou o acompanhamento do programa.
    Failed(TerminalError),
    /// O programa terminou. A saída que ele escreveu já está no snapshot.
    /// Processos deixados em segundo plano ainda podem escrever depois.
    Exited(ExitStatus),
}
