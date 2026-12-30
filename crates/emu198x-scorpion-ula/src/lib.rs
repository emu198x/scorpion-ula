//! Scorpion ZS-256 ULA — Russian extended Spectrum.
//!
//! Source references:
//! - `knowledge/chips/scorpion-ula.md`
//! - Adapted from `../Emu198x-Older/crates/scorpion-ula/src/lib.rs`
//!
//! Same crystal and frame geometry as the 48K (14 MHz, 224 T/line, 312
//! lines, 69,888 T/frame) but no contention — the Scorpion ULA never
//! gates the CPU clock.

use emu198x_bus_sinclair_zx_spectrum::MemoryBus;
use emu198x_bus_sinclair_zx_spectrum::Ula;
use emu198x_bus_sinclair_zx_spectrum::timing::{self, FrameTiming};
use emu198x_sinclair_zx_spectrum_ula::{self as ula_engine, UlaEngine};

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct ScorpionUla {
    #[serde(with = "saved_engine")]
    engine: UlaEngine,
}

/// The engine's saved form. The Scorpion never shows snow, so it keeps the form
/// without snow state that its first saves used, and they still load.
mod saved_engine {
    use super::ula_engine::{self, UlaEngine, without_snow};

    pub use without_snow::serialize;

    /// A restored engine has no timing, so give it the Scorpion's.
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(from: D) -> Result<UlaEngine, D::Error> {
        let mut engine = without_snow::deserialize(from)?;
        engine.set_config(&ula_engine::CONFIG_48K);
        Ok(engine)
    }
}

impl ScorpionUla {
    #[must_use]
    pub fn new() -> Self {
        Self {
            engine: UlaEngine::new(&ula_engine::CONFIG_48K),
        }
    }

    #[must_use]
    pub fn border_color(&self) -> u8 {
        self.engine.border
    }

    /// Reinstall the timing config after a snapshot restore.
    ///
    /// `UlaEngine::config` is `#[serde(skip)]` and deserialises to the
    /// 48K fallback. The Scorpion shares the 48K frame geometry, so this
    /// is a structural mirror of the SOLID variants — it documents that
    /// every variant reattaches explicitly rather than leaning on the
    /// fallback, so the pattern doesn't silently break if the default
    /// ever changes.
    pub fn reattach_config(&mut self) {
        self.engine.set_config(&ula_engine::CONFIG_48K);
    }
}

impl Default for ScorpionUla {
    fn default() -> Self {
        Self::new()
    }
}

impl ScorpionUla {
    /// Advances one half-cycle like [`Ula::tick`], but may leave its drawing
    /// owed. The clock, interrupt and contention are always up to date.
    ///
    /// Call [`Self::settle`] before anything changes screen memory, the screen
    /// shown or the border; before anything reads the framebuffer, the
    /// floating bus or the raster; and before `end_frame` or saving a state.
    #[inline]
    pub fn tick_owing(
        &mut self,
        memory: &dyn MemoryBus,
        cpu_addr: u16,
        cpu_mreq: bool,
        cpu_iorq: bool,
        cpu_rfsh: bool,
        framebuffer: &mut [u8],
    ) {
        self.step::<true>(memory, cpu_addr, cpu_mreq, cpu_iorq, cpu_rfsh, framebuffer);
    }

    /// How many half-cycles the CPU may run without [`Self::tick_owing`]: those
    /// that leave the interrupt line as it is.
    #[inline]
    #[must_use]
    pub fn free_half_cycles(&self) -> u32 {
        self.engine.interrupt_holds_for()
    }

    /// Lets no more than [`Self::free_half_cycles`] pass at once, leaving their
    /// drawing owed. `cpu_iorq` is `/IORQ` before the CPU's last half-cycle.
    #[inline]
    pub fn pass(&mut self, half_cycles: u32, cpu_iorq: bool) {
        self.engine.pass_unheld(half_cycles, false, cpu_iorq);
    }

    /// Draws everything [`Self::tick_owing`] left owed.
    #[inline]
    pub fn settle(&mut self, memory: &dyn MemoryBus, framebuffer: &mut [u8]) {
        self.engine.settle(memory, framebuffer);
    }

    #[inline]
    fn step<const OWING: bool>(
        &mut self,
        memory: &dyn MemoryBus,
        _cpu_addr: u16,
        _cpu_mreq: bool,
        cpu_iorq: bool,
        // Scorpion has no contention and no snow effect.
        _cpu_rfsh: bool,
        framebuffer: &mut [u8],
    ) {
        if OWING {
            self.engine.count_without_drawing();
        } else {
            self.engine.tick_rendering(memory, framebuffer, None);
        }
        self.engine.cpu_clock = true; // No contention.
        self.engine.track_z80_clock(cpu_iorq, false, false);
    }
}

impl Ula for ScorpionUla {
    fn tick(
        &mut self,
        memory: &dyn MemoryBus,
        cpu_addr: u16,
        cpu_mreq: bool,
        cpu_iorq: bool,
        cpu_rfsh: bool,
        framebuffer: &mut [u8],
    ) {
        self.step::<false>(memory, cpu_addr, cpu_mreq, cpu_iorq, cpu_rfsh, framebuffer);
    }

    fn cpu_clock_active(&self) -> bool {
        true
    }

    fn interrupt_active(&self) -> bool {
        self.engine.int_active
    }

    fn floating_bus(&self) -> u8 {
        0xFF
    }

    /// With no tape signal, bit 6 reads back the last speaker bit (bit 4)
    /// written, as on an Issue 3 48K.
    ///
    /// No primary source for the Scorpion's tape input is held. FUSE
    /// (`ula_write`) and ZEsarUX (`out_port_spectrum_fe_issue`) both give
    /// it the Issue 3 read-back, so this follows them.
    fn read_fe(&self, port: u16, keyboard: &[u8; 8]) -> u8 {
        let ear = if self.engine.beeper { 0x40 } else { 0x00 };
        (self.engine.read_fe(port, keyboard) & !0x40) | ear
    }

    fn write_fe(&mut self, val: u8) {
        self.engine.write_fe(val);
    }

    fn frame_timing(&self) -> &FrameTiming {
        &timing::TIMING_SCORPION
    }

    fn end_frame(&mut self) {
        self.engine.end_frame();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One saved value, for a deserializer that needs no format crate.
    enum Field {
        U(u64),
        B(bool),
    }
    impl<'de> serde::de::IntoDeserializer<'de, serde::de::value::Error> for Field {
        type Deserializer = Self;
        fn into_deserializer(self) -> Self {
            self
        }
    }
    impl<'de> serde::Deserializer<'de> for Field {
        type Error = serde::de::value::Error;
        fn deserialize_any<V: serde::de::Visitor<'de>>(
            self,
            visitor: V,
        ) -> Result<V::Value, Self::Error> {
            match self {
                Field::U(n) => visitor.visit_u64(n),
                Field::B(b) => visitor.visit_bool(b),
            }
        }
        serde::forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
            bytes byte_buf option unit unit_struct newtype_struct seq tuple
            tuple_struct map struct enum identifier ignored_any
        }
    }

    struct Blank;
    impl MemoryBus for Blank {
        fn read(&self, _addr: u16) -> u8 {
            0
        }
        fn write(&mut self, _addr: u16, _value: u8) {}
        fn is_contended(&self, _addr: u16) -> bool {
            false
        }
    }

    /// The first saves held these 37 engine fields and no snow state. They
    /// still load, and the chip comes back with its own timing.
    #[test]
    fn an_original_save_loads_with_this_chips_timing() {
        use Field::{B, U};
        // pixel to idle
        let mut fields = vec![U(447), U(10), U(2), B(false), B(false), U(3)];
        fields.extend([B(false), B(true), B(true), B(false), U(0xFF), B(true)]);
        // data_reg to attr_addr
        fields.extend((0..8).map(U));
        // video to z80_iorq_prev2
        fields.extend([B(false), B(true), U(2), B(true)]);
        fields.extend((0..5).map(|_| B(false)));
        // mcycle_fall to data_latch_pending2
        fields.extend([2, 0xc123, timing::SCREEN_WIDTH as u64, 0, 0, 0, 0, 0x3c].map(U));
        assert_eq!(fields.len(), 37);

        // This fails if a field is missing or left unread.
        let from = serde::de::value::SeqDeserializer::<_, serde::de::value::Error>::new(
            fields.into_iter(),
        );
        let mut engine = saved_engine::deserialize(from).expect("an original save loads");
        assert_eq!((engine.border, engine.flash_counter), (2, 3));
        assert_eq!((engine.mcycle_fall, engine.data_latch_pending2), (2, 0x3c));

        // A Scorpion line has 448 pixels, as a 48K line does.
        let mut framebuffer = vec![0; timing::SCREEN_WIDTH * timing::SCREEN_HEIGHT];
        engine.tick_rendering(&Blank, &mut framebuffer, None);
        assert_eq!((engine.pixel, engine.scan), (0, 11));
    }

    #[test]
    fn frame_timing_matches_scorpion_constants() {
        let u = ScorpionUla::new();
        let t = u.frame_timing();
        assert_eq!(t.master_hz, 14_000_000);
        assert_eq!(t.tstates_per_frame, 69_888);
        assert_eq!(t.contention_pattern, [0; 8]);
    }

    #[test]
    fn cpu_clock_is_always_active() {
        let u = ScorpionUla::new();
        assert!(u.cpu_clock_active());
    }
}
