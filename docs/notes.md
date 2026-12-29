# Notes: adsb-decoder

## Stage 1: fields and the CRC

### The message is one 112-bit number

Example: `8D4840D6202CC371C32CE0576098`. That is 28 hex digits of 4 bits each, so 112 bits.
Bit 1 is the first bit sent, on the left.

The first two digits by hand: `8D` = `1000 1101`. DF is the first 5 bits, `10001` = 17.
CA is the next 3 bits, `101` = 5.

| Field | Bits | Size | In this message |
|---|---|---|---|
| DF, downlink format | 1-5 | 5 | 17, meaning ADS-B from a Mode S transponder |
| CA, capability | 6-8 | 3 | 5 |
| ICAO address | 9-32 | 24 | 4840D6, the aircraft's own ID |
| ME, message | 33-88 | 56 | 202CC371C32CE0 |
| PI, parity | 89-112 | 24 | 576098, the CRC |

The first 5 bits of ME are the type code (TC). ME starts with `20` = `0010 0000`, so TC is
`00100` = 4. It says what the rest of ME means, which is stage 2.

To cut a field out, shift it down to bit 0 and mask off the rest. In SystemVerilog this is just
`msg[111:107]`. Watch the numbering: the documents count from 1 on the left, while a
`logic [111:0]` counts from 0 on the right. Document bit n is index 112 - n.

### CRC on a tiny example

A CRC is the remainder of a long division in which subtracting is replaced by XOR. There are no
carries or borrows, which is why it is cheap in hardware.

Send the data `1001` with the generator `1011`. The generator has 4 bits, so the remainder has 3.
Put 3 zeros after the data and divide:

    1001000   bit 1 is 1: XOR 1011 under it
    1011
    -------
    0010000   bit 2 is 0: skip
              bit 3 is 1: XOR 1011 under it
      1011
    -------
    0000110   bit 4 is 0: skip. All data bits are done.

The remainder is `110`. Send it in place of the zeros: `1001110`.

The receiver divides everything it got:

    1001110
    1011
    -------
    0010110
      1011
    -------
    0000000   remainder 000: pass

Why zero? The remainder of "data then zeros" was `110`. Putting `110` where the zeros were XORs
it with itself, and anything XOR itself is 0.

### The real one

Same method with bigger numbers: 88 data bits, a 25-bit generator `1FFF409`, a 24-bit remainder.
There are 88 steps, one per data bit.

The first steps by hand, looking only at the 25 bits under the generator:

    step 1   11A9081   leading bit 1, XOR 1FFF409  ->  0E56488
    step 2   1CAC911   leading bit 1, XOR 1FFF409  ->  0353D18
    step 3   06A7A30   leading bit 0, skip

Between steps, move one place right: shift left by one and bring in the next message bit. The
test `real_message_matches_the_hand_working_in_the_notes` checks these three lines, and the page
shows the same values as "remainder so far". After step 88 the remainder is `000000`.

### What the CRC does and does not catch

XOR has a handy property: remainder(message XOR error) = remainder(message) XOR remainder(error).
A good message has remainder 0, so the result depends only on which bits were damaged, not on
what the message says.

- One wrong bit is always caught. Tested for all 112 positions.
- Two wrong bits are always caught. Tested for all 6,216 pairs.
- Damage that is itself a multiple of the generator is missed, because its own remainder is 0.
  The "Damage it in a way the CRC misses" button does this. It flips 16 bits and still passes.

So "pass" means "no error detected", not "certainly correct".

This zero test is for ADS-B (DF 17 and 18). Other Mode S formats can mix other data, such as an
address, into the last 24 bits.

### Rust compared with C++

| Rust | C++ | Where |
|---|---|---|
| `u128` | no standard 128-bit integer (`__int128` is a compiler extension) | the message |
| `let` / `let mut` | read-only is the default, the reverse of C++ | `Crc::divide` |
| last line without `;` | `return ...;` | `append_parity` |
| `Result<u128, ParseError>` and `?` | an error code or exception that cannot be silently ignored | `parse_hex` |
| `enum` whose cases hold data | `std::variant` | `ParseError` |
| `match` | `switch`, but the compiler insists every case is covered | `decode.rs` |
| `impl fmt::Display` | overloading `operator<<` | `ParseError` |
| `Mutex<State>` | a mutex that owns the data it protects | `wasm.rs` |
| `extern "C"` + `no_mangle` | `extern "C"` | `wasm.rs` |

Shifting a `u128` by 128 or more is a bug, and debug builds stop the program when it happens. In
C++ the same mistake is undefined behaviour.

### Check yourself, stage 1

1. Why does an undamaged message leave remainder 0?
2. What kind of damage does the CRC miss?
3. Why are there 88 division steps and not 112?

<details><summary>Answers</summary>

1. The parity is the remainder of "data then zeros". Sending it in place of the zeros XORs that
   remainder with itself, which gives 0.
2. Any error pattern that is a multiple of the generator, because its own remainder is 0.
3. One step per data bit. After those, only the 24-bit remainder is left.

</details>

### Sources, stage 1

- Junzi Sun, *The 1090 Megahertz Riddle*: [frame layout](https://mode-s.org/1090mhz/content/ads-b/1-basics.html)
  and [error control](https://mode-s.org/1090mhz/content/ads-b/8-error-control.html). The field
  table, the generator and both test messages were checked against these pages on 2026-12-23.
- The book cites ICAO Doc 9871 and RTCA DO-260B. I have not checked those documents directly.

## Stage 2: what the message says

The 56-bit ME field starts with a 5-bit type code (TC). It picks the layout of the other 51 bits.

| TC | Contents | Decoded here |
|---|---|---|
| 1-4 | callsign | yes |
| 9-18 | position with barometric altitude | altitude, only in the 25 ft code |
| 19 | velocity | ground speed or airspeed, and vertical rate |
| 20-22 | position with satellite height | height in metres |
| others | ground position, status and so on | no |

### Callsign

Eight characters of 6 bits. A-Z are 1-26, 0-9 are 48-57, space is 32. From the first message:

    001011 001100 001101 110001 110000 110010 110011 100000
      11     12     13     49     48     50     51     32
       K      L      M      1      0      2      3    space

The digits and space are plain ASCII. The letters are ASCII with the top bits removed ('K' is 75,
and 75 - 64 = 11).

### Altitude

Message `8D40621D58C382D690C8AC2863A7` has the 12-bit altitude field `110000111000`.

    1100001 1 1000    the 8th bit is Q. Q = 1 means steps of 25 ft
    1100001   1000    take Q out and close the gap: 11000011000 = 1560
    25 x 1560 - 1000 = 38000 ft

The -1000 lets the code reach slightly below sea level. If Q is 0 the altitude uses an older code
called Gillham. The program says so and does not guess.

### Velocity

Message `8D485020994409940838175B284F` sends two arrows, one along east-west and one along
north-south:

    east-west     sign 1 (west),  value 9     ->  9 - 1 = 8 kt west
    north-south   sign 1 (south), value 160   ->  160 - 1 = 159 kt south
    speed = sqrt(8^2 + 159^2) = 159.20 kt
    track = 180 + atan(8 / 159) = 182.88 degrees, just west of due south

Why the -1? Zero is reserved for "not available", so every real value is sent one higher. The book
prints -9 and -160 inside its formulas here, but its answers (159.20 and 182.88) match -8 and -159.

Compass angles start at north and go clockwise. The maths function atan2(y, x) starts at the x axis
and goes the other way. Swapping the arguments, atan2(east, north), fixes both.

The vertical rate is the same idea in steps of 64 ft/min: 14 means (14 - 1) x 64 = 832, and the
sign bit says down.

### New Rust ideas

| Rust | C++ | Where |
|---|---|---|
| `Option<i32>`: Some or None | `std::optional<int>` | "not available" values |
| `.map(...)` on an Option | `if (x) x = f(*x);` | `velocity` |
| `code @ 1..=26` | a range check that also names the value | `character` |
| `Vec<Row>` | `std::vector<Row>` | `explain` |

### Check yourself, stage 2

1. A velocity field holds 0. Is the aircraft standing still?
2. An altitude field is `000000010000`. What altitude is it?
3. Why is one flipped bit in ME dangerous without a CRC?

<details><summary>Answers</summary>

1. No. 0 means "not available". Standing still is sent as 1.
2. Q is 1 and the other bits are 0, so 25 x 0 - 1000 = -1000 ft.
3. Almost every bit pattern decodes to something believable, such as a wrong letter or altitude, so
   nothing else would reveal the mistake.

</details>

### Sources, stage 2

The same book, chapters [2](https://mode-s.org/1090mhz/content/ads-b/2-identification.html),
[3](https://mode-s.org/1090mhz/content/ads-b/3-airborne-position.html) and
[5](https://mode-s.org/1090mhz/content/ads-b/5-airborne-velocity.html). The five example
messages come from there. Four have printed answers; the fifth is the other half of the altitude pair
and has the same altitude bits.

## Stage 3: through the noise and back

### The signal

Each bit lasts 1 microsecond and always contains one pulse, 0.5 microseconds long. A pulse in the
first half means 1, in the second half means 0. This is pulse position modulation (PPM). A
"chip" here means one half-bit slot.

    bits     1    0    1    1
    chips   10   01   10   10

In front come 8 microseconds of preamble, 16 chips: `1010000101000000`. Its pulses start at 0, 1.0,
3.5 and 4.5 microseconds. No PPM data can look exactly like it, because it has gaps longer than
data ever has.

We take 8 million samples a second: 4 per chip, 8 per bit, 960 for a whole message. A message can
start between two samples. Then the sample at each pulse edge is only partly covered, for example
0.75 of the full height.

### The noise model and what SNR means here

Noise is random in two directions, I and Q, each a bell curve with standard deviation sigma. The
receiver sees only the magnitude, sqrt((A + I)^2 + Q^2), rounded to 8 bits (0-255). A is the pulse
height, and 0 in a gap.

    SNR = pulse power / noise power = A^2 / (2 sigma^2)       in dB: 10 log10 of that

This is measured while a pulse is on, and counts all the noise in the 8 MHz we sample. Other sources
may use the average power or a different bandwidth, and then the same signal gets a different
number. Energy per bit over noise density, Eb/N0, is 6 dB higher than our SNR, because one pulse
is 4 samples long and 10 log10(4) = 6.

Example: sigma is fixed at 12 steps. At 6 dB the power ratio is 10^0.6 = 3.98, so
A = 12 x sqrt(2 x 3.98) = 33.9 steps, a bit under 3 times the noise.

How do I know the noise is right? For one pulse sample against one gap sample, theory says the
gap wins with probability exp(-SNR / 2) / 2. The test `noise_matches_the_textbook_error_formula`
measures this at 0, 3 and 6 dB with 400,000 random pairs each.

What the model leaves out: other aircraft transmitting at the same time, reflections, pulses with
sloped edges, and a transmitter whose clock runs slightly fast or slow.

### Finding the preamble

Slide a 64-sample window along the signal. 16 of its samples should be pulses ("on") and 48 should
be gaps ("off"). Compare the averages:

    average(on) > 2 x average(off)
    on / 16 > 2 x off / 48
    3 on > 2 off            and off = total - on, so
    5 on > 2 total

No division, only small multiplications, which is what hardware wants. Because it is a ratio, it
works for strong and weak signals alike.

Example with pulses of 100 and gaps of 10: on = 1600, total = 1600 + 480 = 2080. Then 5 x 1600 =
8000 is more than 2 x 2080 = 4160, so it is a preamble. Its score is 3 on - off = 4320.

The score rises as the window slides into place and falls after, so the best score gives the timing.

### Reading the bits

Add up the 4 samples of the first half and the 4 of the second half. The bigger one wins. No
threshold is needed, because each bit carries its own comparison.

### Two bugs the numbers revealed

**The ceiling at 98%.** The first receiver never got above about 98%, even with a very strong signal.
A test that demanded 200 out of 200 failed. All 70 losses in 5,000 messages had the same cause: a
message ending in pulses that happened to fit the preamble, followed by silence, scored higher than
the next real preamble. Fix: after a message, wait until the window holds only new samples.

**Messages dropped half way.** At 9 dB the preamble was found 98% of the time but only 93% of
messages arrived. A better score was allowed to restart reception at any moment, and data bits plus
a little noise sometimes beat the real preamble. In numbers, with pulse height A: a perfect preamble
scores 48A, or 40A if it falls half way between samples. The best that data can do is 32A. Fix: after
the first 4 samples, a new preamble must score 1.5 times better. With 4,000 messages at 7 dB, the
number abandoned went from 319 to 1.

Both looked like "just noise" until I asked why a strong signal should ever fail.

### Why a threshold of 2

4,000 messages per level and 20 seconds of empty noise for each row (`sweep 4000 5`, after changing
the two numbers in `preamble_score`):

| on/off ratio | received at 5 dB | at 6 dB | at 7 dB | at 9 dB | false starts per second |
|---|---|---|---|---|---|
| 1.5 | 23.1% | 57.3% | 84.9% | 99.6% | 5,692 |
| 1.75 | 23.6% | 58.0% | 84.5% | 99.6% | 261 |
| **2** | 18.2% | 53.1% | 85.1% | 99.6% | 2.9 |
| 2.25 | 7.5% | 33.6% | 71.8% | 99.4% | none seen |
| 2.5 | 2.1% | 13.5% | 43.1% | 95.8% | none seen |

It is a trade. 1.75 receives a little more of the weak signals but wakes up 90 times more often for
nothing. That matters because a false start passes the CRC by luck about once in 2^24 (16.8 million).
As an estimate, that is a made-up message every 18 hours at 1.75, and every 2 months at 2.

### New Rust ideas

| Rust | C++ | Where |
|---|---|---|
| `wrapping_mul` | unsigned overflow, which C++ allows silently | `Rng::next` |
| `Some(r) if condition =>` | an extra `if` inside a `case` | `Receiver::push` |
| `as_mut()?` | `if (!ptr) return nullopt;` | `Receiver::push` |
| `.map(...).collect()` | `std::transform` into a new vector | `transmit` |
| `thread::scope` | threads that are joined automatically, so they may borrow locals | `sweep.rs` |

### Check yourself, stage 3

1. Why compare "on" with "off" and not with a fixed number?
2. SNR goes up by 6 dB. What happens to the pulse height A?
3. Why must a later preamble score 1.5 times better to interrupt a message?

<details><summary>Answers</summary>

1. A fixed level would be too high for distant aircraft and too low when the noise rises. The ratio
   adjusts itself.
2. It doubles. 6 dB is 4 times the power, and power goes as A squared.
3. Data bits can partly imitate a preamble, up to 2/3 of a perfect score. With noise on top they
   sometimes won, and a good message was thrown away.

</details>

### Sources, stage 3

- Signal format: the book's [introduction](https://mode-s.org/1090mhz/content/introduction.html).
- Random numbers: SplitMix64, checked against the example values on
  [Rosetta Code](https://rosettacode.org/wiki/Pseudo-random_numbers/Splitmix64).

## Stage 4: the hardware

    samples -> preamble_detector -> bit_slicer -> crc24_serial
                                              \-> 112-bit shift register

One 8-bit sample goes in per clock. Nothing is stored for later: each message comes out 4 clocks
after its last sample. A slower input is fine too, because every module waits for `valid`.

### Running totals (preamble_detector)

The Rust model adds up 64 samples for every new sample. In hardware that would be 64 numbers to add
in one clock. But when the window slides by one, only one sample enters and one leaves:

    window   3 5 2 7      sum 17
    next     5 2 7 4      sum 17 + 4 - 3 = 18

The total needs one such update. The "on" sum covers four groups of four samples, so four samples
enter and four leave.

The test 5 x on > 2 x total needs no multiplier. 5 x on is (on << 2) + on, and a fixed shift is
just wiring.

The work is split over two clocks (a pipeline): update the sums, then compare them. The sample
travels along in its own registers, so that the hit and the sample it belongs to arrive together.

### One signed number per bit (bit_slicer)

Two sums and a comparison would do. It is smaller to add the first four samples and subtract the
last four, and look at the sign:

    samples 90 95 88 91 | 12 9 15 11      +364 - 47 = +317, positive, so 1

### The CRC as a shift register (crc24_serial)

The long division of stage 1 only ever needs the "remainder so far". For each new bit, shift it in.
If a 1 falls off the top, XOR the generator in. The tiny message `1001110`, with 3 register bits:

    bit in     1    0    0    1    1    1    0
    register  001  010  100  010  101  000  000     after each bit
                              ^         ^
                              a 1 fell off here, so XOR

At the first mark the register held 100 and the new bit was 1. Shift: 1|001. A 1 fell off, so XOR
the lower bits of 1011, which are 011: 001 XOR 011 = 010. The final 000 means pass.

The generator has 25 bits but the register only 24. The top bit of the generator always meets the 1
that fell off and cancels it, so it never has to be stored. The Rust test
`the_serial_version_gives_every_partial_remainder` checks that both forms give the same numbers at
every step.

### Area and speed

`syn/run.sh` maps the design to a small ECP5 FPGA with Yosys and nextpnr. The numbers are in
`results/synthesis.txt`. Most of the area is flip-flops: the 64-sample window alone is 64 x 8 = 512,
and the message register 112.

The slowest path starts at the stored best score, goes through the "1.5 times better" comparison to
the start decision, and ends at the slicer's `busy` register. To go faster, that comparison is the
place to add a pipeline register. There is no need: one sample per clock only needs 8 MHz.

One thing the tools disagreed on: Verilator accepts `window <= '{default: '0}`, but this Yosys does
not, so the reset is written as a loop.

### Three SystemVerilog points

- `<=` in `always_ff` updates all registers together at the clock edge. That is why
  `window[i] <= window[i-1]` in a loop shifts by one, and does not copy one value everywhere.
- Widths are chosen from the largest possible value: 64 samples x 255 = 16320 needs 14 bits.
- The start decision uses `busy` and `count` from registers, and the slicer's next state uses the
  start decision. There is no loop, because registers sit in between.

### Check yourself, stage 4

1. Why does the total never drift, although it is only ever updated and never recomputed?
2. Why does the slicer not need the old balance at the first sample of a bit?
3. What would happen to the CRC if `bit_first` were stuck at 0?

<details><summary>Answers</summary>

1. The numbers are whole numbers, so nothing is rounded, and every sample added is later subtracted
   exactly once. Reset clears the window and the sums together.
2. Each bit is judged on its own, so it starts from 0.
3. Each message would start from the remainder of the one before. That is harmless after a good
   message (remainder 0), but after a bad one the next good message would fail.

</details>

## Stage 5: does the hardware do what the model does?

Rust writes files of 8-bit samples. The simulated circuit (Verilator) and the Rust receiver both
read the same files, and each writes a list of events:

    P 136 1246
    M 1032 8e9b52aeb450d6bf98abab695204 000000 1

P is a preamble: sample number and score. M is a message: sample number, the bits, the remainder,
and 1 if it was accepted.

Every line must be identical. The two are written differently on purpose. Rust adds 64 samples
afresh each time and the hardware keeps running totals, so a mistake in one is unlikely to be
copied in the other.

The inputs are random messages at 17 noise levels and random times, 1 second of empty noise,
messages with no pause, a strong message on top of a weak one, and streams that are not radio at
all (random bytes, only 0 and 255) to reach the largest sums. Each file runs twice: with a sample on
every clock, and with random idle clocks.

**Can the comparison fail?** `tb/mutants.sh` damages the hardware in one place at a time and checks
that the comparison notices. The first time, one fault survived: letting the timing slide for 5
samples and not 4. In 23.7 million samples, no input ever depended on that limit. So I added one that
does, two aircraft starting 0 to 12 samples apart, and now that fault is caught too. The results are
in `results/mutants.txt`.

### A wrong message that passes the CRC

With 10,000 messages per level, the CRC passed on three wrong messages. By luck alone that should
happen about once in 16.8 million. All three were the sent message shifted right by one bit: the
receiver had started exactly 1 microsecond early.

    sent   8f2bddb36245f36c0512b4e29a90   1000 1111 ...
    got    4795eed9b122f9b602895a714d48   0100 0111 ...

The CRC cannot see this. A good message is a multiple of the generator. If its last bit is 0,
dropping that 0 divides it by x, and the result is still a multiple. It is like 420 and 42: both are
multiples of 7.

What gives it away is the downlink format. 10001 (17) turned into 01000 (8). So the receiver now
accepts a message only if the CRC passes and the format is 17 or 18. The same check stops the
all-zero message, whose remainder is 0 with any generator.

### Check yourself, stage 5

1. Why run every file a second time with idle clocks?
2. The model and the hardware agree on everything. Does that show the receiver is good?
3. Why does the CRC not notice a message shifted by one bit?

<details><summary>Answers</summary>

1. A register that forgets to check `valid` works perfectly when a sample arrives on every clock.
2. No. It shows they behave the same. If the idea is bad, both are bad in the same way. Stage 6
   measures how good it is.
3. If the last bit is 0, the shifted message is still a multiple of the generator.

</details>

## Stage 6: how weak can the signal be?

For each level from 0 to 16 dB: 10,000 random messages, each at a random time (including fractions
of a sample) inside 144 microseconds of noise.

- **Preamble found**: a start was reported within 2 samples (half a chip) of the truth.
- **Received**: the message was accepted and all 112 bits are right.

### Error bars

If 8 of 10 messages arrive, the true rate is not exactly 80%. The Wilson interval gives the range of
true rates that fit the result: 49% to 94% for 8 of 10. With 10,000 trials it shrinks to about plus
or minus 1 point in the middle of the curve. It also behaves well at the ends, where 0 out of 100
does not mean "impossible".

These intervals cover only the luck of the draw. They say nothing about how well the noise model
matches a real antenna.

### Reading the chart

The preamble curve is always to the left: hearing that somebody spoke is easier than catching every
word. To receive a message, the start and all 112 bits must be right. Even a 0.5% chance of error
per bit leaves only 0.995^112 = 57% of messages.

### Check yourself, stage 6

1. Why is the received curve steeper than an error rate for one bit would be?
2. At 0 dB no message out of 10,000 arrived. Can we say it never happens?
3. What would you change first to receive weaker messages?

<details><summary>Answers</summary>

1. All 112 bits must survive, so a small change in the error rate per bit is raised to the power
   of 112.
2. No. Only that the rate is probably below about 0.04%, the top of the interval.
3. For example correct 1 wrong bit using the remainder. Each single flipped bit gives its own
   remainder (the two-bit test of stage 1 shows this), so a table can say which bit it was. The risk is accepting more wrong messages.

</details>

## The page and the manual

### From a distance to a signal

The first tab needs a signal strength for each plane (`model/src/tower.rs`). In open air, twice the
distance leaves a quarter of the power. In dB that is

    SNR = 10 - 20 * log10(km / 100) - extra noise

Example: at 200 km, log10(2) = 0.301, so the SNR is 10 - 6.02 = 3.98 dB. The chart of stage 6 says that
about 2 of 100 messages arrive there. At 50 km it is 16.02 dB and nearly all arrive.

The 10 dB at 100 km was chosen so that the edge falls on the screen. It is not a measurement of a real
aerial. Everything after that number is the same noise, detector and CRC as in the tests.

### The same message again

Each message on the page is sent with a seed. The seed decides all the noise, so "Take its last message
apart" does not need to store the signal. It sends the same bits with the same seed, and the same
bits break.

### Making the manual again

The manual is written in Typst. The code in it is cut out of the source files when it is built, and the
chart is read from `results/detection.csv`, so neither can go out of date unnoticed. The numbers in the
text do have to be checked by hand.

    python docs/manual/screenshots.py     # after a change to the page: pictures and marks (Playwright, Edge)
    python docs/manual/cover.py           # after a change to the covers
    typst compile --root . --font-path docs/manual/fonts --ignore-system-fonts docs/manual/manual.typ docs/ADSB_Decoder_Manual.pdf
    typst compile --root . --font-path docs/manual/fonts --ignore-system-fonts --pages 1 --ppi 100 docs/manual/manual.typ docs/manual/cover.png
