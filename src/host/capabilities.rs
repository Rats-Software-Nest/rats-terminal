//! Capacidades indicadas pelo ambiente do terminal hospedeiro.

/// Indicação conservadora de suporte a cores de 24 bits pelo ambiente.
pub fn truecolor() -> bool {
    matches!(
        std::env::var("COLORTERM").as_deref(),
        Ok("truecolor" | "24bit")
    )
}
