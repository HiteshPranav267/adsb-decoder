# adsb-decoder

[![The page: drag planes around a radio tower and see which messages it can still read](docs/ui.png)](https://hiteshpranav267.github.io/adsb-decoder/)

A receiver for the messages aircraft broadcast on 1090 MHz, written in SystemVerilog and checked
sample for sample against a Rust model.

It takes 8-bit magnitude samples at 8 MS/s, finds the preamble, recovers the 112 bits and checks
the CRC. The Rust side also reads the callsign, altitude and velocity, and makes the noisy test
signals. There is no radio in this project: every signal here is simulated.

## How to use it

**Live page: [hiteshpranav267.github.io/adsb-decoder](https://hiteshpranav267.github.io/adsb-decoder/)**. Nothing to install, and it works on a phone.

1. You are the radio tower. **Drag a plane** to the right until you lose it, or turn up the radio noise.
2. Type your own callsign and press **Send**. The tower reads it back.
3. Open **One message** and tap a bit to damage it. **The signal** and **The check** show how the receiver notices.
4. In **How far?**, guess how many of 100 messages get through, then send them.

Six short missions at the top lead through all of this, and you can skip them. The page runs the same Rust code
as the tests. The aircraft are invented, and the step from distance to signal strength is a simple formula.

<a href="docs/ADSB_Decoder_Manual.pdf"><img src="docs/manual/cover.png" alt="Cover of the manual: an airliner shouting ones and zeros at an aerial" width="170" align="right"></a>

**[Read the manual](docs/ADSB_Decoder_Manual.pdf)** (PDF, 28 pages): what ADS-B is, how the receiver
works with an example on paper, a tour of the page, the Rust code line by line, and a one-page quick guide.

### Run it yourself

You need Rust and its WebAssembly target: `rustup target add wasm32-unknown-unknown`

    cd model
    cargo test
    cargo run --bin decode -- 8D4840D6202CC371C32CE0576098
    cargo run --bin build_ui

Then open `ui/index.html`.

The hardware checks need Linux or WSL with Verilator, Yosys and nextpnr
([OSS CAD Suite](https://github.com/YosysHQ/oss-cad-suite-build) has all three):

    bash tb/run.sh            # circuit against Rust, about 26 million samples, twice
    bash tb/run.sh build/full 10000   # the same on every message behind the chart
    bash tb/mutants.sh        # damage the circuit and check that the comparison notices
    bash syn/run.sh           # area and speed on an ECP5 FPGA

The chart comes from `cargo run --release --bin sweep`, run in `model/`.

## Results

![Detection rate against signal-to-noise ratio](docs/detection.svg)

10,000 random messages per point, at random times, seeds 6000 to 6016
([all numbers](results/detection.csv)):

| SNR | Preamble found | Message received (95% interval) |
|---|---|---|
| 0 dB | 0.52% | 0.00% (0.00-0.04) |
| 3 dB | 12.72% | 0.04% (0.02-0.10) |
| 4 dB | 30.89% | 2.44% (2.15-2.76) |
| 5 dB | 56.74% | 18.40% (17.65-19.17) |
| 6 dB | 81.88% | 53.54% (52.56-54.52) |
| 7 dB | 96.07% | 84.28% (83.55-84.98) |
| 8 dB | 99.34% | 96.62% (96.25-96.96) |
| 9 dB | 99.85% | 99.54% (99.39-99.66) |
| 10 dB | 99.97% | 99.92% (99.84-99.96) |
| 12 dB | 100.00% | 100.00% (99.96-100.00) |
| 16 dB | 100.00% | 100.00% (99.96-100.00) |

SNR is pulse power over noise power, A^2 / (2 sigma^2), while a pulse is on and with all the noise in
the 8 MHz sampled band. Eb/N0 is 6 dB higher.

In 60 seconds of empty noise (480 million samples) the receiver started by mistake 144 times, about
2.4 times a second. None of those passed the CRC ([numbers](results/noise.csv)).

Size and speed on a small FPGA (Lattice ECP5-25F, speed grade 6, Yosys and nextpnr, from
[`bash syn/run.sh`](results/synthesis.txt)):

| Logic cells | Flip-flops | Max clock, 3 placement seeds | Clock needed |
|---|---|---|---|
| 468 (1.9% of the chip) | 761 | 92, 93 and 95 MHz | 8 MHz |

This is a place-and-route estimate. It has not run on a real board.

## What is checked, and how

| Claim | How |
|---|---|
| The circuit and the Rust receiver report the same events | random and hand-picked inputs, 212 million samples and 392,530 events, run with and without idle clocks: [no difference](results/cosim.csv) |
| The comparison can fail | 10 deliberate faults in the circuit, [all noticed](results/mutants.txt) |
| Any 1 or 2 flipped bits are caught by the CRC | every case, on one message (112 and 6,216) |
| Every 25 ft altitude code is decoded | every case (2,048) |
| Callsign, altitude and velocity are read correctly | four published examples with printed answers, plus made-up edge cases |
| The noise has the right strength | random, against the textbook error formula at 3 levels |

Nothing here is formally proved.

## What I learned

- A strong signal that still fails 2% of the time is a bug, not noise. The end of one message looked
  like the start of the next.
- Finding the preamble is not enough. Data bits sometimes looked like a better preamble and
  interrupted a good message. A stricter restart rule took reception at 9 dB from 93% to over 99%.
- A CRC does not notice a message read exactly one bit early. Three such messages turned up in
  170,000, so the receiver also checks the message format.

The full story, with the maths worked by hand, is in [docs/notes.md](docs/notes.md).

## Known limits

- Simulated signals only. The noise model leaves out overlapping traffic, reflections, sloped pulse
  edges and transmitter clock error. Real reception will be worse than the chart.
- Not decoded: positions (CPR), altitudes in the older Gillham code, ground positions, status
  messages, and the shorter 56-bit Mode S messages.
- The CRC is used only to reject messages, not to repair them.
- 8 MS/s is more than a cheap RTL-SDR dongle can deliver, so recordings from one would need a
  version with fewer samples per bit. The optional dongle stage has not been done.
- For learning only, not for navigation. It never transmits.

## Credit

Message formats, the CRC generator and all example messages come from Junzi Sun,
[The 1090 Megahertz Riddle](https://mode-s.org/1090mhz/). The ICAO and RTCA documents behind it were
not checked directly.
