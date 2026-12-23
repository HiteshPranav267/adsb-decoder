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
[5](https://mode-s.org/1090mhz/content/ads-b/5-airborne-velocity.html). All five example messages
and their answers come from there.
