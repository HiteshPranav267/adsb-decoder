//! Stage 2: what the 56-bit ME field says. The type code (TC) picks the layout.
//! Layouts and examples: Junzi Sun, The 1090 Megahertz Riddle, ADS-B chapters 2, 3 and 5.

/// Each case carries only the data that makes sense for it. In C++ this would be a
/// std::variant of small structs.
#[derive(Debug, PartialEq)]
pub enum Payload {
    Identification { callsign: String },
    Position { altitude: Altitude },
    Velocity { motion: Motion, vertical_rate: Option<i32> }, // ft/min, up is positive
    Unsupported,
}

#[derive(Debug, PartialEq)]
pub enum Altitude {
    BarometricFeet(i32),
    GnssMetres(u32),
    Gillham, // the older 100 ft code, not decoded here
    Missing,
}

/// `Option` is either Some(value) or None, so "not sent" cannot be mistaken for 0.
#[derive(Debug, PartialEq)]
pub enum Motion {
    /// Speeds towards east and north, in knots.
    Ground { east: Option<i32>, north: Option<i32> },
    /// Heading in 1/1024 of a turn, clockwise from magnetic north, and airspeed in knots.
    Air { heading: Option<u32>, airspeed: Option<u32>, is_true_airspeed: bool },
    UnknownSubtype,
}

/// Cut out `len` bits starting at `start`, where bit 1 is the first bit sent.
pub fn bits(msg: u128, start: u32, len: u32) -> u32 {
    (msg >> (112 - (start + len - 1))) as u32 & ((1 << len) - 1)
}

/// Six-bit characters: A-Z are 1-26, space is 32, 0-9 are 48-57. Others are unused.
pub fn character(code: u32) -> char {
    match code as u8 {
        code @ 1..=26 => (b'A' + code - 1) as char,
        code @ (32 | 48..=57) => code as char, // same as ASCII
        _ => '#',
    }
}

/// Speeds and rates are sent as value + 1, so that 0 can mean "not available".
fn offset_by_one(raw: u32) -> Option<i32> {
    if raw == 0 { None } else { Some(raw as i32 - 1) }
}

fn signed(is_negative: u32, value: i32) -> i32 {
    if is_negative == 1 { -value } else { value }
}

pub fn decode(msg: u128) -> Payload {
    match bits(msg, 33, 5) {
        1..=4 => {
            let letters = (0..8).map(|i| character(bits(msg, 41 + 6 * i, 6)));
            let callsign: String = letters.collect();
            Payload::Identification { callsign: callsign.trim_end().to_string() }
        }
        9..=18 => Payload::Position { altitude: barometric(bits(msg, 41, 12)) },
        20..=22 => Payload::Position { altitude: match bits(msg, 41, 12) {
            0 => Altitude::Missing,
            metres => Altitude::GnssMetres(metres),
        }},
        19 => velocity(msg),
        _ => Payload::Unsupported,
    }
}

fn barometric(raw: u32) -> Altitude {
    if raw == 0 {
        return Altitude::Missing;
    }
    let q = raw >> 4 & 1; // the 8th of the 12 bits
    if q == 0 {
        return Altitude::Gillham;
    }
    // Close the gap left by Q: 7 bits above it, 4 bits below it.
    let n = (raw >> 5) << 4 | raw & 0xF;
    Altitude::BarometricFeet(25 * n as i32 - 1000)
}

fn velocity(msg: u128) -> Payload {
    let subtype = bits(msg, 38, 3);
    // Subtypes 2 and 4 are the supersonic versions, in steps of 4 knots.
    let step = if subtype == 2 || subtype == 4 { 4 } else { 1 };
    let motion = match subtype {
        1 | 2 => Motion::Ground {
            // `map` changes the value inside a Some and leaves None alone.
            east: offset_by_one(bits(msg, 47, 10)).map(|v| signed(bits(msg, 46, 1), v * step)),
            north: offset_by_one(bits(msg, 58, 10)).map(|v| signed(bits(msg, 57, 1), v * step)),
        },
        3 | 4 => Motion::Air {
            heading: if bits(msg, 46, 1) == 1 { Some(bits(msg, 47, 10)) } else { None },
            airspeed: offset_by_one(bits(msg, 58, 10)).map(|v| (v * step) as u32),
            is_true_airspeed: bits(msg, 57, 1) == 1,
        },
        _ => Motion::UnknownSubtype,
    };
    let vertical_rate =
        offset_by_one(bits(msg, 70, 9)).map(|v| signed(bits(msg, 69, 1), v * 64));
    Payload::Velocity { motion, vertical_rate }
}

/// Length and direction of the ground speed: knots, and degrees clockwise from north.
pub fn speed_and_track(east: i32, north: i32) -> (f64, f64) {
    let (east, north) = (east as f64, north as f64);
    // atan2 usually takes (y, x) and measures from the x axis. Compass angles start
    // at north, so the arguments swap places.
    (east.hypot(north), east.atan2(north).to_degrees().rem_euclid(360.0))
}

pub fn heading_degrees(raw: u32) -> f64 {
    raw as f64 * 360.0 / 1024.0
}

// ---------- the same decoding, laid out for people to read ----------

/// One line of working: which bits, their raw value, and what they mean.
pub struct Row {
    pub start: u32,
    pub len: u32,
    pub name: &'static str,
    pub meaning: String,
}

/// A one-line summary for the top of the table.
pub fn headline(msg: u128) -> String {
    match decode(msg) {
        Payload::Identification { callsign } => format!("Callsign {callsign}"),
        Payload::Position { altitude } => match altitude {
            Altitude::BarometricFeet(feet) => format!("Altitude {feet} ft"),
            Altitude::GnssMetres(metres) => format!("Height {metres} m, from satellites"),
            Altitude::Gillham => "Altitude in the older Gillham code, not decoded here".into(),
            Altitude::Missing => "Altitude not available".into(),
        },
        Payload::Velocity { motion, vertical_rate } => {
            let sideways = match motion {
                Motion::Ground { east: Some(east), north: Some(north) } => {
                    let (speed, track) = speed_and_track(east, north);
                    format!("Ground speed {speed:.2} kt, track {track:.2} degrees")
                }
                Motion::Ground { .. } => "Ground speed not available".into(),
                Motion::Air { heading, airspeed, .. } => {
                    let speed = airspeed.map_or("not available".into(), |v| format!("{v} kt"));
                    let heading = heading.map_or("not available".into(),
                        |raw| format!("{:.2} degrees", heading_degrees(raw)));
                    format!("Airspeed {speed}, heading {heading}")
                }
                Motion::UnknownSubtype => "Unknown velocity subtype".into(),
            };
            match vertical_rate {
                Some(rate) => format!("{sideways}, vertical rate {rate} ft/min"),
                None => format!("{sideways}, vertical rate not available"),
            }
        }
        Payload::Unsupported => format!("Type code {} is not decoded here", bits(msg, 33, 5)),
    }
}

pub fn explain(msg: u128) -> Vec<Row> {
    let mut rows = Vec::new(); // a growable array, like std::vector
    // A small helper that remembers `rows`, like a C++ lambda capturing by reference.
    let mut add = |start, len, name, meaning: String| rows.push(Row { start, len, name, meaning });
    let raw = |start, len| bits(msg, start, len);
    let minus_one = |value: Option<i32>, unit: &str| match value {
        Some(value) => format!("{value} {unit}"),
        None => "0 means not available".into(),
    };

    let tc = raw(33, 5);
    match decode(msg) {
        Payload::Identification { .. } => {
            add(33, 5, "Type code", "1 to 4: identification".into());
            add(38, 3, "Category", "aircraft category number, not looked up here".into());
            for i in 0..8 {
                let start = 41 + 6 * i;
                add(start, 6, "Character", match character(raw(start, 6)) {
                    ' ' => "space".into(),
                    '#' => "unused code".into(),
                    letter => letter.to_string(),
                });
            }
        }
        Payload::Position { altitude } => {
            let kind = if tc <= 18 { "9 to 18: position, barometric altitude" }
                       else { "20 to 22: position, satellite height" };
            add(33, 5, "Type code", kind.into());
            match altitude {
                Altitude::BarometricFeet(feet) => {
                    add(41, 12, "Altitude field", "take out the Q bit, then join the rest".into());
                    add(48, 1, "Q bit", "1: steps of 25 ft".into());
                    add(41, 12, "Altitude", format!("25 x {} - 1000 = {feet} ft", (feet + 1000) / 25));
                }
                Altitude::GnssMetres(metres) => add(41, 12, "Height", format!("{metres} m")),
                Altitude::Gillham => add(48, 1, "Q bit", "0: Gillham code, not decoded here".into()),
                Altitude::Missing => add(41, 12, "Altitude field", "0 means not available".into()),
            }
            add(55, 34, "Latitude, longitude", "in CPR form, not decoded here".into());
        }
        Payload::Velocity { motion, vertical_rate } => {
            add(33, 5, "Type code", "19: velocity".into());
            match motion {
                Motion::Ground { east, north } => {
                    add(38, 3, "Subtype", "1 or 2: ground speed".into());
                    add(46, 1, "East-west sign", "0 is east, 1 is west".into());
                    add(47, 10, "East-west speed", minus_one(east, "kt towards east"));
                    add(57, 1, "North-south sign", "0 is north, 1 is south".into());
                    add(58, 10, "North-south speed", minus_one(north, "kt towards north"));
                }
                Motion::Air { heading, airspeed, is_true_airspeed } => {
                    add(38, 3, "Subtype", "3 or 4: airspeed".into());
                    add(46, 1, "Heading status", "1 if a heading was sent".into());
                    if let Some(turn) = heading {
                        add(47, 10, "Heading", format!("{turn} x 360 / 1024 = {:.2} degrees", heading_degrees(turn)));
                    }
                    let kind = if is_true_airspeed { "true airspeed" } else { "indicated airspeed" };
                    add(57, 1, "Airspeed type", kind.into());
                    add(58, 10, "Airspeed", minus_one(airspeed.map(|v| v as i32), "kt"));
                }
                Motion::UnknownSubtype => add(38, 3, "Subtype", "not a known subtype".into()),
            }
            add(69, 1, "Vertical sign", "0 is up, 1 is down".into());
            add(70, 9, "Vertical rate", minus_one(vertical_rate, "ft/min, in steps of 64"));
        }
        Payload::Unsupported => add(33, 5, "Type code", match tc {
            5..=8 => "position on the ground, not decoded here",
            28 | 29 | 31 => "aircraft status or operation status, not decoded here",
            _ => "not decoded here",
        }.into()),
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crc::ADSB;

    // Published examples, with the answers printed in the book chapters named above.
    // ALTITUDE_ODD has no printed altitude, but its altitude bits equal those of ALTITUDE.
    const CALLSIGN: u128 = 0x8D4840D6202CC371C32CE0576098;
    const ALTITUDE: u128 = 0x8D40621D58C382D690C8AC2863A7;
    const ALTITUDE_ODD: u128 = 0x8D40621D58C386435CC412692AD6;
    const GROUND_SPEED: u128 = 0x8D485020994409940838175B284F;
    const AIRSPEED: u128 = 0x8DA05F219B06B6AF189400CBC33F;

    /// Overwrite some bits, to build cases the book has no example of.
    fn with_bits(msg: u128, start: u32, len: u32, value: u128) -> u128 {
        let shift = 112 - (start + len - 1);
        let mask = ((1u128 << len) - 1) << shift;
        msg & !mask | value << shift
    }

    fn vertical(msg: u128) -> Option<i32> {
        match decode(msg) {
            Payload::Velocity { vertical_rate, .. } => vertical_rate,
            other => panic!("not a velocity message: {other:?}"),
        }
    }

    #[test]
    fn published_examples_pass_the_crc() {
        for msg in [CALLSIGN, ALTITUDE, ALTITUDE_ODD, GROUND_SPEED, AIRSPEED] {
            assert_eq!(ADSB.remainder(msg), 0);
        }
    }

    #[test]
    fn callsign_example() {
        assert_eq!(decode(CALLSIGN), Payload::Identification { callsign: "KLM1023".into() });
    }

    #[test]
    fn altitude_examples() {
        let expected = Payload::Position { altitude: Altitude::BarometricFeet(38000) };
        assert_eq!(decode(ALTITUDE), expected);
        assert_eq!(decode(ALTITUDE_ODD), expected);
    }

    #[test]
    fn ground_speed_example() {
        assert_eq!(decode(GROUND_SPEED), Payload::Velocity {
            motion: Motion::Ground { east: Some(-8), north: Some(-159) },
            vertical_rate: Some(-832),
        });
        let (speed, track) = speed_and_track(-8, -159);
        assert_eq!(format!("{speed:.2} {track:.2}"), "159.20 182.88");
    }

    #[test]
    fn airspeed_example() {
        assert_eq!(decode(AIRSPEED), Payload::Velocity {
            motion: Motion::Air { heading: Some(694), airspeed: Some(375), is_true_airspeed: true },
            vertical_rate: Some(-2304),
        });
        assert_eq!(format!("{:.2}", heading_degrees(694)), "243.98");
    }

    #[test]
    fn tracks_follow_the_compass() {
        for (east, north, track) in [(0, 9, 0.0), (9, 0, 90.0), (0, -9, 180.0), (-9, 0, 270.0)] {
            assert_eq!(speed_and_track(east, north), (9.0, track));
        }
    }

    #[test]
    fn every_25_ft_code_is_decoded() {
        for n in 0..2048u32 {
            let raw = (n >> 4) << 5 | 1 << 4 | n & 0xF; // put the Q bit back in
            assert_eq!(barometric(raw), Altitude::BarometricFeet(25 * n as i32 - 1000));
        }
    }

    #[test]
    fn missing_and_unsupported_values_are_not_invented() {
        let altitude = |msg| match decode(msg) {
            Payload::Position { altitude } => altitude,
            other => panic!("not a position message: {other:?}"),
        };
        assert_eq!(altitude(with_bits(ALTITUDE, 41, 12, 0)), Altitude::Missing);
        assert_eq!(altitude(with_bits(ALTITUDE, 48, 1, 0)), Altitude::Gillham);
        assert_eq!(altitude(with_bits(ALTITUDE, 33, 5, 20)), Altitude::GnssMetres(0b110000111000));
        assert_eq!(vertical(with_bits(GROUND_SPEED, 70, 9, 0)), None);
        assert_eq!(vertical(with_bits(GROUND_SPEED, 69, 1, 0)), Some(832));
        assert_eq!(decode(with_bits(CALLSIGN, 33, 5, 31)), Payload::Unsupported);
    }

    #[test]
    fn supersonic_subtype_uses_4_knot_steps() {
        let Payload::Velocity { motion, .. } = decode(with_bits(GROUND_SPEED, 38, 3, 2)) else { panic!() };
        assert_eq!(motion, Motion::Ground { east: Some(-32), north: Some(-636) });
    }

    /// Run every type code and subtype through the reader, to be sure none panics.
    #[test]
    fn explaining_never_panics() {
        for start in 0..256u128 {
            for rest in [0, (1 << 48) - 1, 0x5555_5555_5555, 0xAAAA_AAAA_AAAA] {
                let msg = (0x8D4840D6 << 56 | start << 48 | rest) << 24;
                assert!(!headline(msg).is_empty());
                assert!(!explain(msg).is_empty());
            }
        }
    }
}
