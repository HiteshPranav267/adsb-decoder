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
Stage 1 done (2026-12-23): fields and CRC in Rust (`model/`), interactive page (`ui/`),
notes in `docs/notes.md`.
Stage 2 done (2026-12-23): callsign, 25 ft altitude, satellite height, velocity. Not decoded:
Gillham altitude, positions (CPR), ground position and status messages.
Stage 3 done (2026-12-23): noisy 8 MS/s signal, preamble detector and bit recovery in Rust, and a
playable radio on the page. Hitesh to confirm: detector ratio 2 (trade-off table in the notes).
Next: stage 4.
