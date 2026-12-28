//! Zsh, por meio de `ZDOTDIR`.

use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
    process::{self, Command},
};

/// Diretório que o usuário já usava, para o `.zshenv` devolver.
const ORIGINAL: &str = "RATS_TERMINAL_ZDOTDIR";

const FILES: [(&str, &str); 2] = [
    ("integration.zsh", include_str!("integration.zsh")),
    (".zshenv", include_str!("zshenv.zsh")),
];

/// Arquivos da integração com o Zsh, prontos para uso.
///
/// ```no_run
/// use rats_terminal::emulator::shell::ZshIntegration;
/// use std::process::Command;
///
/// // Um diretório de dados da aplicação, que só o usuário possa alterar.
/// let zsh = ZshIntegration::install("/home/ana/.local/share/rats/term/zsh")?;
/// let mut command = Command::new("zsh");
/// assert!(zsh.apply(&mut command));
/// # Ok::<(), std::io::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct ZshIntegration {
    directory: PathBuf,
}

impl ZshIntegration {
    /// Grava os arquivos em um diretório, que é criado se faltar. O que já está
    /// atualizado não é tocado, então pode ser chamado a cada abertura.
    ///
    /// O Zsh executa esses arquivos. Use um caminho absoluto em que outros
    /// usuários não possam escrever, e nunca o diretório de configuração do
    /// usuário: um `.zshenv` que esteja ali seria substituído.
    pub fn install(directory: impl Into<PathBuf>) -> io::Result<Self> {
        let directory = directory.into();
        if !directory.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "o diretório da integração precisa ser absoluto",
            ));
        }
        fs::create_dir_all(&directory)?;
        for (name, content) in FILES {
            let path = directory.join(name);
            if fs::read(&path).is_ok_and(|current| current == content.as_bytes()) {
                continue;
            }
            // Outro terminal pode estar abrindo agora, e não pode ler um arquivo
            // pela metade.
            let partial = directory.join(format!("{name}.{}", process::id()));
            fs::write(&partial, content)?;
            fs::rename(&partial, &path)?;
        }
        Ok(Self { directory })
    }

    /// Prepara o comando para carregar a integração. Devolve falso, sem mudar
    /// nada, se o programa não é o Zsh.
    ///
    /// Só vale para um Zsh interativo que leia os arquivos de configuração. Se
    /// `/etc/zsh/zshenv` define outro `ZDOTDIR`, ele prevalece e a integração não
    /// é carregada.
    pub fn apply(&self, command: &mut Command) -> bool {
        if Path::new(command.get_program()).file_name() != Some(OsStr::new("zsh")) {
            return false;
        }
        let chosen = command
            .get_envs()
            .find(|(name, _)| *name == "ZDOTDIR")
            .map(|(_, value)| value.map(OsStr::to_owned));
        match chosen.unwrap_or_else(|| std::env::var_os("ZDOTDIR")) {
            Some(original) => command.env(ORIGINAL, original),
            None => command.env_remove(ORIGINAL),
        };
        command.env("ZDOTDIR", &self.directory);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_an_absolute_directory() {
        let error = ZshIntegration::install("zsh").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn changes_only_zsh() {
        let zsh = ZshIntegration {
            directory: "/dados".into(),
        };
        for program in ["bash", "/bin/sh", "zsh-static", "/zsh/fish"] {
            let mut command = Command::new(program);
            assert!(!zsh.apply(&mut command));
            assert_eq!(command.get_envs().count(), 0);
        }
    }

    #[test]
    fn keeps_the_directory_of_the_command() {
        let zsh = ZshIntegration {
            directory: "/dados".into(),
        };
        let environment = |command: &Command| {
            let mut found: Vec<_> = command
                .get_envs()
                .map(|(name, value)| format!("{name:?}={value:?}"))
                .collect();
            found.sort();
            found
        };
        let mut command = Command::new("/usr/bin/zsh");
        command.env("ZDOTDIR", "/meu");
        assert!(zsh.apply(&mut command));
        assert_eq!(
            environment(&command),
            [
                r#""RATS_TERMINAL_ZDOTDIR"=Some("/meu")"#,
                r#""ZDOTDIR"=Some("/dados")"#
            ]
        );
        let mut command = Command::new("zsh");
        command.env_remove("ZDOTDIR");
        assert!(zsh.apply(&mut command));
        assert_eq!(
            environment(&command),
            [
                r#""RATS_TERMINAL_ZDOTDIR"=None"#,
                r#""ZDOTDIR"=Some("/dados")"#
            ]
        );
    }
}
