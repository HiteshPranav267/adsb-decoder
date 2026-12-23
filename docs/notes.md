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

### Sources

- Junzi Sun, *The 1090 Megahertz Riddle*: [frame layout](https://mode-s.org/1090mhz/content/ads-b/1-basics.html)
  and [error control](https://mode-s.org/1090mhz/content/ads-b/8-error-control.html). The field
  table, the generator and both test messages were checked against these pages on 2026-12-23.
- The book cites ICAO Doc 9871 and RTCA DO-260B. I have not checked those documents directly.
