//! Owns the independent exact composition candidates; no quality presets.
pub(super) struct Exact {
    pub(super) sun: bool,
    pub(super) pcf: bool,
    pub(super) pcf_rect: bool,
    pub(super) bounce_zero: bool,
    bloom_zero: bool,
}
impl Exact {
    pub(super) fn from_env() -> Self {
        let yes = |name| std::env::var(name).as_deref() == Ok("1");
        Self {
            sun: yes("PLUSD_COMPOSE_EXACT_SUN"),
            pcf: yes("PLUSD_COMPOSE_EXACT_PCF"),
            pcf_rect: yes("PLUSD_COMPOSE_PCF_RECT"),
            bounce_zero: yes("PLUSD_COMPOSE_BOUNCE_ZERO"),
            bloom_zero: yes("PLUSD_COMPOSE_BLOOM_ZERO"),
        }
    }
    /// Bit 22 is unused. Only set with zero night vision (all integer flags
    /// remain exactly representable in binary32).
    pub(super) fn bloom_word(&self, night: f32) -> f32 {
        if self.bloom_zero && night == 0.0 {
            4_194_304.0
        } else {
            0.0
        }
    }
}
#[cfg(test)]
mod tests {
    use super::Exact;
    #[test]
    fn bloom_flag_preserves_lower_bits_and_night_fraction() {
        let flags = Exact {
            sun: true,
            pcf: true,
            pcf_rect: true,
            bounce_zero: true,
            bloom_zero: true,
        };
        let lower = 2_097_152.0 + 1_048_576.0 + 524_288.0 + 8192.0 + 128.0 + 64.0 + 32.0;
        assert_eq!((lower + flags.bloom_word(0.0)) % 4_194_304.0, lower);
        assert_eq!(flags.bloom_word(0.125), 0.0);
    }
}
