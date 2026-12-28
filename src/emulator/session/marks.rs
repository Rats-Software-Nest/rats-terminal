//! Marcas do shell, pelo OSC 133.
//!
//! O protocolo vem do FinalTerm: `A` começa o prompt, `B` começa o que o usuário
//! digita, `C` começa a saída e `D` termina o comando. O texto digitado chega em
//! `C`, na opção `cmdline_url` do kitty, porque lê-lo da tela o misturaria com
//! sugestões e com o prompt da direita.

/// Caracteres guardados de um comando. O resto é cortado.
const COMMAND_LIMIT: usize = 8192;

#[derive(Debug, PartialEq, Eq)]
pub(in crate::emulator) enum Mark {
    Prompt,
    Output { command: Option<String> },
    Finished { exit_code: Option<i32> },
}

impl Mark {
    /// Lê os dados de um OSC. `None` se não é uma marca ou se ela não muda nada
    /// aqui, como `B`. Opções desconhecidas são ignoradas.
    pub fn parse(data: &[u8]) -> Option<Self> {
        let mut fields = data.strip_prefix(b"133;")?.split(|byte| *byte == b';');
        match fields.next()? {
            // `k` diferente de `i` é a continuação de um prompt.
            b"A" => fields
                .filter_map(|field| field.strip_prefix(b"k="))
                .all(|kind| kind == b"i")
                .then_some(Self::Prompt),
            b"C" => Some(Self::Output {
                command: fields
                    .find_map(|field| field.strip_prefix(b"cmdline_url="))
                    .and_then(decode_command),
            }),
            b"D" => Some(Self::Finished {
                exit_code: fields
                    .next()
                    .and_then(|code| std::str::from_utf8(code).ok()?.parse().ok()),
            }),
            _ => None,
        }
    }
}

/// Desfaz o `%XX`. Controles viram espaços, exceto quebras de linha e tabulações.
pub(in crate::emulator) fn decode_command(encoded: &[u8]) -> Option<String> {
    let mut bytes = Vec::with_capacity(encoded.len());
    let mut rest = encoded;
    while let [first, tail @ ..] = rest {
        let escaped = tail
            .first_chunk::<2>()
            .filter(|_| *first == b'%')
            .and_then(|digits| {
                let high = char::from(digits[0]).to_digit(16)?;
                let low = char::from(digits[1]).to_digit(16)?;
                u8::try_from(high * 16 + low).ok()
            });
        let used = if escaped.is_some() { 3 } else { 1 };
        bytes.push(escaped.unwrap_or(*first));
        rest = &rest[used..];
    }
    let text: String = String::from_utf8_lossy(&bytes)
        .chars()
        .take(COMMAND_LIMIT)
        .map(|ch| match ch {
            '\n' | '\t' => ch,
            _ if ch.is_control() => ' ',
            _ => ch,
        })
        .collect();
    (!text.trim().is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(command: &str) -> Option<Mark> {
        Some(Mark::Output {
            command: Some(command.into()),
        })
    }

    #[test]
    fn reads_the_marks_and_ignores_unknown_options() {
        assert_eq!(Mark::parse(b"133;A"), Some(Mark::Prompt));
        assert_eq!(Mark::parse(b"133;A;aid=1;k=i;x"), Some(Mark::Prompt));
        let none = Some(Mark::Output { command: None });
        assert_eq!(Mark::parse(b"133;C"), none);
        assert_eq!(Mark::parse(b"133;C;x=1;cmdline_url="), none);
        let finished = |exit_code| Some(Mark::Finished { exit_code });
        assert_eq!(Mark::parse(b"133;D"), finished(None));
        assert_eq!(Mark::parse(b"133;D;0"), finished(Some(0)));
        assert_eq!(Mark::parse(b"133;D;130;aid=2"), finished(Some(130)));
    }

    #[test]
    fn rejects_what_is_not_a_mark() {
        for data in [
            &b"133"[..],
            b"133;",
            b"133;B",
            b"133;AB",
            b"133;P;k=i",
            b"133;A;k=s",
            b"1337;A",
            b"0;133;A",
        ] {
            assert_eq!(Mark::parse(data), None, "{}", data.escape_ascii());
        }
        for code in ["x", "", "99999999999", "1.5", "\u{ff}"] {
            let data = format!("133;D;{code}");
            let expected = Some(Mark::Finished { exit_code: None });
            assert_eq!(Mark::parse(data.as_bytes()), expected, "{code}");
        }
    }

    #[test]
    fn decodes_the_command() {
        let parse = |text: &str| Mark::parse(format!("133;C;cmdline_url={text}").as_bytes());
        assert_eq!(parse("ls%20-l%3B%c3%A9"), output("ls -l;é"));
        assert_eq!(parse("a%0Ab%1Bc%09d"), output("a\nb c\td"));
        // Codificação incompleta fica como está, e bytes inválidos são trocados.
        assert_eq!(parse("50%%2"), output("50%%2"));
        assert_eq!(parse("%4é%FF"), output("%4é\u{fffd}"));
        assert_eq!(parse(&"x".repeat(9000)), output(&"x".repeat(COMMAND_LIMIT)));
    }
}
