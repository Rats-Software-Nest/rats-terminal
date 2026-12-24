//! Núcleo de emulação de terminal, em desenvolvimento.
//!
//! Este módulo ainda não oferece API. PTY, parser, grade, histórico e sessões
//! entram em submódulos próprios, cada um no marco que o implementa.
//!
//! O núcleo não depende do módulo `host`, do Ratatui, do Crossterm nem do
//! rats-runtime, e não desenha nada. Linux é a única plataforma prevista
//! inicialmente.
