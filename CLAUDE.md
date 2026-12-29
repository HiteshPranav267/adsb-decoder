# adsb-decoder

Decode the ADS-B messages aircraft broadcast on 1090 MHz, in SystemVerilog, with a
Rust reference model.

## Key facts
- Extended squitter: 112 bits, 1 Mbit/s, pulse position modulation
- 8 us preamble with pulses at 0, 1.0, 3.5 and 4.5 us
- Last 24 bits are a CRC (generator 0x1FFF409). A clean message leaves remainder 0
- Known-good test message: 8D4840D6202CC371C32CE0576098 (aircraft 4840D6)

## Stages
1. Rust: split the message into fields and check the CRC by hand, then in code
2. Rust: decode callsign, altitude and velocity from known messages
3. Rust: turn bits into a noisy sampled signal, then recover them
4. SystemVerilog: preamble detector, bit slicer, serial CRC-24
5. Check RTL against Rust using Verilator, sweeping the noise level
6. Plot detection rate against signal-to-noise ratio
7. Optional: recorded data from a cheap RTL-SDR dongle

## Rules
- No radio hardware needed for stages 1-6. Receive only, never transmit.
- Use messages from public datasets or ones we generate, and credit the source.

## Status
Stages 1-6 done (2026-12-23). Stage 7 (recorded data) not done: it needs an RTL-SDR dongle, and
the design's 8 MS/s is more than one can deliver, so it would need fewer samples per bit.

- 1-2: fields, CRC, callsign, 25 ft altitude, satellite height, velocity (`model/`)
- 3: noisy 8 MS/s signal, preamble detector, bit recovery (`signal.rs`, `receiver.rs`)
- 4: `rtl/`, about 92 MHz on an ECP5 (`syn/run.sh`)
- 5: circuit and Rust identical on 212 million samples (`tb/run.sh`), 10 of 10 faults caught
- 6: 10,000 messages per level (`sweep`), chart in `docs/detection.svg`

- Page rebuilt 2026-12-29 as a sky to play with (`ui/`, `tower.rs`): six missions, six tabs, all results from Rust
- Manual, 28 pages: `docs/ADSB_Decoder_Manual.pdf`, sources in `docs/manual/` (how to rebuild: end of `docs/notes.md`)

Not decoded: positions (CPR), Gillham altitude, ground position, status, 56-bit messages.
Nothing is formally proved.

Settled 2026-12-24 (Hitesh left it to Claude): detector ratio 2 (trade-off table in the notes, stage 3), 8 MS/s with
4 samples per pulse. Next: Hitesh does the check questions at the end of each stage in `docs/notes.md`.
