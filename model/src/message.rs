//! Reading a hex message and cutting it into its named fields.

use std::fmt;

/// Everything that can be wrong with the text. Unlike a C++ enum, each case can
/// carry its own data (closer to std::variant).
#[derive(Debug, PartialEq)]
pub enum ParseError {
    NotHex { position: usize },
    WrongLength { found: usize },
}

// Display is what `{}` uses when printing, like overloading operator<<.
impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ParseError::NotHex { position } => {
                write!(f, "character {position} is not a hex digit (0-9, A-F)")
            }
            ParseError::WrongLength { found } => {
                write!(f, "a message is 28 hex digits, but this has {found}")
            }
        }
    }
}

/// Turn 28 hex digits into 112 bits. `Result` is either Ok(value) or Err(reason).
/// The caller cannot get at the value without dealing with the error case.
pub fn parse_hex(text: &str) -> Result<u128, ParseError> {
    let text = text.trim();
    let mut value: u128 = 0;
    let mut count = 0;
    for ch in text.chars() {
        count += 1;
        // `ok_or` turns "no digit" into our error, and `?` returns it straight away.
        let digit = ch.to_digit(16).ok_or(ParseError::NotHex { position: count })?;
        // After 32 digits the oldest ones fall off the top. That is harmless,
        // because the length check below rejects the text anyway.
        value = value << 4 | digit as u128;
    }
    if count != 28 {
        return Err(ParseError::WrongLength { found: count });
    }
    Ok(value)
}

/// Where a field sits. Bit 1 is the first bit sent.
#[derive(Clone, Copy)]
pub struct Field {
    pub name: &'static str, // a string that lives as long as the program, like a literal
    pub start: u32,
    pub len: u32,
}

pub const FIELDS: [Field; 6] = [
    Field { name: "DF (downlink format)", start: 1, len: 5 },
    Field { name: "CA (capability)", start: 6, len: 3 },
    Field { name: "ICAO address", start: 9, len: 24 },
    Field { name: "ME (message)", start: 33, len: 56 },
    Field { name: "PI (parity)", start: 89, len: 24 },
    // The type code is the first part of ME, so it comes last and overlaps it.
    Field { name: "TC (type code, inside ME)", start: 33, len: 5 },
];

impl Field {
    /// Shift the field down to bit 0, then mask off everything above it.
    /// SystemVerilog would write msg[hi:lo].
    pub fn extract(&self, msg: u128) -> u64 {
        let last = self.start + self.len - 1;
        (msg >> (112 - last)) as u64 & ((1 << self.len) - 1)
    }

    pub fn contains(&self, position: u32) -> bool {
        position >= self.start && position < self.start + self.len
    }
}

/// DF 17 is ADS-B from a Mode S transponder, DF 18 from other equipment.
/// Some other formats mix extra data into the parity, so "remainder 0" is not
/// the right test for them.
pub fn is_adsb(msg: u128) -> bool {
    matches!(FIELDS[0].extract(msg), 17 | 18)
}

/// The final decision on a received message. The CRC alone is not enough: it also passes
/// for all zeros, and for a good message read one bit early (see the notes, stage 5).
pub fn accept(msg: u128, remainder: u32) -> bool {
    remainder == 0 && is_adsb(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KNOWN_GOOD: &str = "8D4840D6202CC371C32CE0576098";

    #[test]
    fn splits_the_known_message() {
        let msg = parse_hex(KNOWN_GOOD).unwrap(); // unwrap: crash if it is an Err
        let values = FIELDS.map(|field| field.extract(msg)); // |x| ... is a lambda
        assert_eq!(values, [17, 5, 0x4840D6, 0x202CC371C32CE0, 0x576098, 4]);
        assert!(is_adsb(msg));
    }

    #[test]
    fn the_crc_alone_would_accept_these() {
        use crate::crc::ADSB;
        let early = parse_hex(KNOWN_GOOD).unwrap() >> 1; // ends in 0, so nothing is lost
        for msg in [0, early] {
            assert_eq!(ADSB.remainder(msg), 0);
            assert!(!accept(msg, 0));
        }
    }

    #[test]
    fn main_fields_cover_every_bit_exactly_once() {
        for position in 1..=112 {
            let owners = FIELDS[..5].iter().filter(|f| f.contains(position)).count();
            assert_eq!(owners, 1, "bit {position}");
        }
    }

    #[test]
    fn accepts_lowercase_and_outer_spaces() {
        let messy = format!("  {}\n", KNOWN_GOOD.to_lowercase());
        assert_eq!(parse_hex(&messy), parse_hex(KNOWN_GOOD));
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(parse_hex(""), Err(ParseError::WrongLength { found: 0 }));
        assert_eq!(parse_hex(&KNOWN_GOOD[1..]), Err(ParseError::WrongLength { found: 27 }));
        assert_eq!(parse_hex(&"F".repeat(40)), Err(ParseError::WrongLength { found: 40 }));
        assert_eq!(parse_hex("8D4G"), Err(ParseError::NotHex { position: 4 }));
        assert_eq!(parse_hex("8D✈"), Err(ParseError::NotHex { position: 3 }));
    }
}
