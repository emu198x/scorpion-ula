# scorpion-ula

The Scorpion ZS-256's ULA, the video chip of the Russian extended Spectrum,
as a Rust crate you can use on its own.

| Crate | Registry |
|---|---|
| [`emu198x-scorpion-ula`](https://github.com/emu198x/scorpion-ula/tree/main/crates/emu198x-scorpion-ula) | [crates.io](https://crates.io/crates/emu198x-scorpion-ula) |

Part of [Emu198x](https://emu198x.github.io/), a family of cycle-accurate
retro-computing emulators. The Scorpion ZS-256 uses it.

## What it models

The Scorpion's ULA has the 48K's crystal and frame geometry: 14 MHz, 224
T-states a line, 312 lines, 69,888 T-states a frame. Unlike the 48K, it
never gates the CPU clock, so there is no contention and no snow effect.

It implements the `Ula` trait from `emu198x-bus-sinclair-zx-spectrum` over
the shared video engine in `emu198x-sinclair-zx-spectrum-ula`, and adds the
variant's own timing and port decoding. The machine ticks it every half-cycle
before the CPU and reads its pins between ticks. It renders palette indices;
RGBA conversion is a separate stage.

It models one Scorpion ULA. The source does not distinguish chip revisions,
and I have not checked whether any revision behaves differently.

## Using it

```rust
use emu198x_bus_sinclair_zx_spectrum::Ula;
use emu198x_scorpion_ula::ScorpionUla;

let ula = ScorpionUla::new();
assert!(ula.cpu_clock_active());
assert_eq!(ula.frame_timing().tstates_per_frame, 69_888);
```

The [API documentation](https://docs.rs/emu198x-scorpion-ula) is on docs.rs.

### Save states

Version 0.2 preserves the video engine's pending fetches, border output
latch, VidEN and falling-edge phase and address in serialized state. Its
positional binary layout differs from 0.1. Callers must version their
enclosing save format and reject older payloads before decoding; missing
pipeline state cannot be recovered exactly. The Rust stepping API and
hardware algorithms are unchanged. After a restore the owner must call
`reattach_config` to reinstall the immutable timing configuration.

## How it is checked

The crate has unit tests in its source and one test file,
[`tests/no_contention.rs`](https://github.com/emu198x/scorpion-ula/blob/main/crates/emu198x-scorpion-ula/tests/no_contention.rs).
None of them names a hardware source or a reference emulator.

| Area | Checked against |
|---|---|
| Frame timing constants: 14 MHz master clock, 69,888 T-states a frame, empty contention pattern | The constants the crate itself declares; no source named |
| The CPU clock is live for two whole frames | A contract the test pins; no source named |

No test here compares the crate with a recording from a real Scorpion.

## Known accuracy bugs

Every Emu198x chip shares one issue tracker, in the
[emulator's repository](https://github.com/emu198x/emu198x/issues?q=is%3Aissue%20is%3Aopen%20label%3Achip%3Ascorpion-ula),
where this chip's issues carry the `chip:scorpion-ula` label. This list was
last checked against it on 10 December 2026.

No accuracy bugs are open against this chip.

## Uncertainties

These are places where I don't know that the crate is right.

- **The tape input, bit 6 of port $FE.** With no tape signal, bit 6 reads
  back the last speaker bit written, as on an Issue 3 48K. I hold no
  primary source for the Scorpion's tape input. FUSE and ZEsarUX both give
  it that read-back, so the crate follows them.
- **Contention leaking in from the shared engine.** The no-contention test
  does not guard against it. Its header says so: removing the guard and
  making the clock query read the engine leaves the test green. A real
  guard would have to drive a whole machine and compare instruction
  timings.

## Not modelled

Nothing is recorded as deliberately left out.

## Reporting a difference from real hardware

Open an issue on
[emu198x/emu198x](https://github.com/emu198x/emu198x/issues/new/choose),
whether you use this crate on its own or inside the emulator. This
repository takes pull requests but not issues, so that every report is in
one place and nobody has to know which chip is at fault before filing.

The most useful reports name the Scorpion model and revision, include the
program or timing sequence, and say what real hardware does and how you
know: a manual page, a recording, or a measurement.

## Contributing

See the [contributing guide](https://github.com/emu198x/.github/blob/main/CONTRIBUTING.md).
A fix should cite the hardware source it follows and come with a test that
fails without it.

## Releases and licence

The crate is versioned on its own and bumps only when it changes; see the
[changelog](https://github.com/emu198x/scorpion-ula/blob/main/crates/emu198x-scorpion-ula/CHANGELOG.md).
Releases go through release-plz: merging its release pull request tags the
crate and publishes it.

Licensed under MIT or Apache-2.0, whichever you prefer. The repository's
`docs/provenance.md` says how we checked the code.
