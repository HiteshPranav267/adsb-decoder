# adsb-decoder

![The page part way through the CRC long division](docs/ui.png)

Decoding the messages aircraft broadcast on 1090 MHz, first in Rust and later in SystemVerilog.
So far (stage 1 of 7) it splits a message into its fields and checks the CRC.

## Run it

You need Rust, plus the WebAssembly target: `rustup target add wasm32-unknown-unknown`

    cd model
    cargo test
    cargo run --bin decode -- 8D4840D6202CC371C32CE0576098
    cargo run --bin build_ui

Then open `ui/index.html`. Click bits to damage the message and step through the division to see
whether the CRC notices. The page runs the same Rust code as the tests, compiled to WebAssembly.

## What is checked

| Claim | How |
|---|---|
| One published message splits into the right fields | example test |
| Two published messages give remainder 0, and their parity can be rebuilt | example tests |
| Any 1 flipped bit is caught | all 112 positions, on one message |
| Any 2 flipped bits are caught | all 6,216 pairs, on one message |
| Damage shaped like the generator is missed | all 88 positions, on one message |
| Bad input is rejected with a reason | example tests |

Nothing is formally proved, and there is no random testing yet.

## What I learned

See [docs/notes.md](docs/notes.md), which works a 7-bit CRC by hand before the real one.

## Known limits

- The payload is not decoded yet: no callsign, position or speed.
- The CRC only detects errors. It does not correct them.
- "Remainder 0" is the right test for ADS-B (DF 17 and 18), not for every Mode S format.
- For learning only, not for navigation.

## Credit

The format, the generator and both test messages come from Junzi Sun,
[The 1090 Megahertz Riddle](https://mode-s.org/1090mhz/).
