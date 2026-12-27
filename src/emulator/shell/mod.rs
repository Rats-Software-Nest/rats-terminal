//! Integração com o shell, para que ele marque os comandos com OSC 133.
//!
//! O Zsh é o primeiro shell integrado. Nenhum arquivo do usuário muda: o Zsh lê
//! primeiro os da integração, que carregam a configuração dele em seguida. Sem a
//! integração, ou com outro shell, a emulação continua igual, só sem blocos.

mod zsh;

pub use zsh::ZshIntegration;
