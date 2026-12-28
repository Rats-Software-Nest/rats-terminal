//! Eventos produzidos pelo parser e o cabeçalho comum das sequências.

use std::fmt;

/// O que o parser reconheceu. Os dados valem só durante a chamada.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum Event<'a> {
    /// Texto imprimível, nunca vazio. Um mesmo texto pode chegar em várias
    /// partes, conforme a divisão da entrada. UTF-8 inválido vira U+FFFD.
    Text(&'a str),
    /// Caractere de controle C0, ou C1 (0x80 a 0x9F) codificado em UTF-8. Um C1
    /// nunca inicia uma sequência.
    Control(u8),
    /// Sequência ESC. `private` e `params` ficam sempre vazios.
    Escape(Sequence<'a>),
    /// Sequência CSI.
    Csi(Sequence<'a>),
    /// Conteúdo de uma sequência OSC terminada, sem os delimitadores. Não é
    /// garantido que seja UTF-8.
    Osc(&'a [u8]),
    /// Início de uma sequência DCS. Os dados chegam em seguida, em partes.
    DcsStart(Sequence<'a>),
    /// Parte dos dados da sequência DCS aberta. O total não tem limite.
    DcsData(&'a [u8]),
    /// Fim da sequência DCS aberta. `complete` é falso se ela foi interrompida.
    DcsEnd { complete: bool },
}

/// Partes que identificam uma sequência ESC, CSI ou DCS.
#[derive(Clone, Copy, Debug)]
pub struct Sequence<'a> {
    /// Marcador privado: `<`, `=`, `>` ou `?`.
    pub private: Option<u8>,
    pub params: &'a Params,
    /// Bytes entre 0x20 e 0x2F.
    pub intermediates: &'a [u8],
    pub final_byte: u8,
}

/// Parâmetros numéricos de uma sequência.
#[derive(Clone)]
pub struct Params {
    values: [u16; Self::LIMIT],
    len: usize,
    /// Bit ligado quando o valor é subparâmetro do anterior.
    nested: u64,
}

impl Params {
    /// Quantidade máxima de valores, somando os subparâmetros.
    pub const LIMIT: usize = 64;

    /// Percorre os parâmetros. Cada item traz o valor e os subparâmetros,
    /// separados por `:` na entrada. Valores omitidos são zero, e os maiores que
    /// 65535 ficam nesse limite.
    pub fn iter(&self) -> impl Iterator<Item = &[u16]> {
        let mut start = 0;
        std::iter::from_fn(move || {
            if start == self.len {
                return None;
            }
            let end = (start + 1..self.len)
                .find(|index| self.nested & (1 << index) == 0)
                .unwrap_or(self.len);
            let group = &self.values[start..end];
            start = end;
            Some(group)
        })
    }

    fn push(&mut self, nested: bool) -> bool {
        if self.len == Self::LIMIT {
            return false;
        }
        self.values[self.len] = 0;
        self.nested |= u64::from(nested) << self.len;
        self.len += 1;
        true
    }
}

impl fmt::Debug for Params {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// Acumula o cabeçalho de uma sequência até o byte final.
#[derive(Clone, Debug)]
pub(super) struct Header {
    private: Option<u8>,
    params: Params,
    intermediates: [u8; 2],
    intermediate_count: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Rejected {
    Malformed,
    Oversized,
}

impl Header {
    pub(super) const fn new() -> Self {
        Self {
            private: None,
            params: Params {
                values: [0; Params::LIMIT],
                len: 0,
                nested: 0,
            },
            intermediates: [0; 2],
            intermediate_count: 0,
        }
    }

    pub(super) fn clear(&mut self) {
        self.private = None;
        self.params.len = 0;
        self.params.nested = 0;
        self.intermediate_count = 0;
    }

    pub(super) fn has_intermediates(&self) -> bool {
        self.intermediate_count > 0
    }

    /// Recebe um byte entre 0x3C e 0x3F.
    pub(super) fn mark_private(&mut self, byte: u8) -> Result<(), Rejected> {
        if self.private.is_some() || self.params.len > 0 || self.has_intermediates() {
            return Err(Rejected::Malformed);
        }
        self.private = Some(byte);
        Ok(())
    }

    /// Recebe um dígito, `;` ou `:`.
    pub(super) fn parameter(&mut self, byte: u8) -> Result<(), Rejected> {
        if self.has_intermediates() {
            return Err(Rejected::Malformed);
        }
        // O primeiro valor existe mesmo que só o separador apareça.
        if self.params.len == 0 {
            self.params.push(false);
        }
        if byte.is_ascii_digit() {
            let value = &mut self.params.values[self.params.len - 1];
            *value = value
                .saturating_mul(10)
                .saturating_add((byte - b'0').into());
        } else if !self.params.push(byte == b':') {
            return Err(Rejected::Oversized);
        }
        Ok(())
    }

    pub(super) fn intermediate(&mut self, byte: u8) -> Result<(), Rejected> {
        let slot = self
            .intermediates
            .get_mut(self.intermediate_count)
            .ok_or(Rejected::Oversized)?;
        *slot = byte;
        self.intermediate_count += 1;
        Ok(())
    }

    pub(super) fn finish(&self, final_byte: u8) -> Sequence<'_> {
        Sequence {
            private: self.private,
            params: &self.params,
            intermediates: &self.intermediates[..self.intermediate_count],
            final_byte,
        }
    }
}
