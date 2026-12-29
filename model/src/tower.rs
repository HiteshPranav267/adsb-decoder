//! The sky on the web page: build a message for a made-up aircraft, send it through the
//! noise, and see what the tower gets. The radio and the receiver are the same ones the
//! tests and the hardware comparison use.

use crate::crc::ADSB;
use crate::experiment::TRIAL_SAMPLES;
use crate::message::accept;
use crate::payload::{self, Altitude, Motion, Payload};
use crate::receiver::{Event, Receiver};
use crate::signal::{self, PREAMBLE_SAMPLES, Rng};

// ---------- the aircraft: values -> 112 bits ----------

/// DF 17, capability 5, the aircraft's address, then the 56 bits of contents. The parity
/// goes on the end.
fn assemble(icao: u32, contents: u64) -> u128 {
    let head = (17 << 3 | 5) as u128; // 8 bits
    ADSB.append_parity(head << 80 | ((icao & 0xFF_FFFF) as u128) << 56 | contents as u128)
}

/// The reverse of `payload::character`. None if ADS-B has no code for this letter.
fn character_code(ch: char) -> Option<u64> {
    match ch {
        'A'..='Z' => Some(ch as u64 - 'A' as u64 + 1),
        ' ' | '0'..='9' => Some(ch as u64),
        _ => None,
    }
}

/// Up to 8 characters. Shorter names are filled up with spaces.
pub fn callsign_message(icao: u32, callsign: &str) -> Option<u128> {
    if callsign.chars().count() > 8 {
        return None;
    }
    let mut contents = 4 << 3; // type code 4, category 0 (not given)
    for ch in format!("{:<8}", callsign.to_ascii_uppercase()).chars() {
        contents = contents << 6 | character_code(ch)?;
    }
    Some(assemble(icao, contents))
}

/// Barometric altitude in steps of 25 ft. The position bits stay 0: they are not decoded here.
pub fn altitude_message(icao: u32, feet: i32) -> u128 {
    let n = ((feet.clamp(-1000, 50_175) + 1000) / 25) as u64;
    let field = (n >> 4) << 5 | 1 << 4 | n & 0xF; // put the Q bit in
    assemble(icao, 11 << 51 | field << 36)
}

/// Ground speed as two arrows, in knots towards east and north. No vertical rate is sent.
pub fn speed_message(icao: u32, east: i32, north: i32) -> u128 {
    let arrow = |v: i32| ((v < 0) as u64) << 10 | (v.unsigned_abs().min(1022) + 1) as u64;
    assemble(icao, 19 << 51 | 1 << 48 | arrow(east) << 32 | arrow(north) << 21)
}

// ---------- the way to the tower ----------

/// Distance to signal strength. The shape is real: in open air, twice as far means a
/// quarter of the power, 6 dB less. The starting point, 10 dB at 100 km, is chosen to put
/// the interesting part on the screen. It is not a measurement of any aircraft.
pub fn snr_at(distance_km: f64, extra_noise_db: f64) -> f64 {
    10.0 - 20.0 * (distance_km.max(1.0) / 100.0).log10() - extra_noise_db
}

/// One message sent through noise, and what came out.
pub struct Link {
    pub samples: Vec<u8>,
    pub start: f64,                   // where the message really begins
    pub received: Option<(i32, u128, u32)>, // where the receiver began, the bits, the remainder
}

pub fn send(msg: u128, snr_db: f64, seed: u32) -> Link {
    let mut rng = Rng(seed as u64);
    let start = 32.0 + 128.0 * rng.uniform();
    let samples = signal::transmit(msg, start, TRIAL_SAMPLES, snr_db, &mut rng);
    let (mut candidate, mut received) = (-1, None);
    for event in Receiver::new().push_all(&samples) {
        match event {
            Event::Preamble { at, .. } => candidate = at as i32 + 1 - PREAMBLE_SAMPLES as i32,
            Event::Message { msg, remainder, .. } => received = Some((candidate, msg, remainder)),
        }
    }
    Link { samples, start, received }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Silence = 0,       // no 112 bits came out
    ThrownAway = 1,    // bits came out, but the checks failed
    Heard = 2,         // accepted, and every bit is right
    HeardWrongly = 3,  // accepted, and something is wrong
}

pub fn judge(sent: u128, link: &Link) -> Outcome {
    match link.received {
        None => Outcome::Silence,
        Some((_, msg, remainder)) if !accept(msg, remainder) => Outcome::ThrownAway,
        Some((_, msg, _)) if msg == sent => Outcome::Heard,
        Some(_) => Outcome::HeardWrongly,
    }
}

/// The few words that go on an aircraft's label: which line, and what to write there.
pub fn label(msg: u128) -> (&'static str, String) {
    match payload::decode(msg) {
        Payload::Identification { callsign } => ("callsign", callsign),
        Payload::Position { altitude: Altitude::BarometricFeet(feet) } => ("altitude", format!("{feet} ft")),
        Payload::Velocity { motion: Motion::Ground { east: Some(east), north: Some(north) }, .. } =>
            ("speed", format!("{:.0} kt", payload::speed_and_track(east, north).0)),
        _ => ("other", payload::headline(msg)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The published message from the book, rebuilt from its callsign.
    #[test]
    fn rebuilds_a_published_message() {
        assert_eq!(callsign_message(0x4840D6, "klm1023"), Some(0x8D4840D6202CC371C32CE0576098));
    }

    #[test]
    fn callsigns_survive_the_round_trip() {
        for name in ["A", "RUST1", "ZZZZZZZZ", "CHAI 88", "01234567"] {
            let msg = callsign_message(0xABCDEF, name).unwrap();
            assert_eq!(payload::decode(msg), Payload::Identification { callsign: name.into() });
            assert_eq!(ADSB.remainder(msg), 0);
        }
        assert_eq!(callsign_message(1, "TOOLONG99"), None);
        assert_eq!(callsign_message(1, "NO-DASH"), None);
        assert_eq!(callsign_message(1, "✈"), None);
    }

    #[test]
    fn every_25_ft_altitude_survives_the_round_trip() {
        for n in 0..2048 {
            let feet = 25 * n - 1000;
            let msg = altitude_message(0x800001, feet);
            assert_eq!(payload::decode(msg), Payload::Position { altitude: Altitude::BarometricFeet(feet) });
            assert!(accept(msg, ADSB.remainder(msg)));
        }
    }

    #[test]
    fn speeds_survive_the_round_trip() {
        for (east, north) in [(0, 0), (-8, -159), (450, 0), (-1022, 1022)] {
            assert_eq!(payload::decode(speed_message(1, east, north)), Payload::Velocity {
                motion: Motion::Ground { east: Some(east), north: Some(north) }, vertical_rate: None });
        }
    }

    #[test]
    fn twice_the_distance_costs_6_db() {
        assert_eq!(snr_at(100.0, 0.0), 10.0);
        assert!((snr_at(50.0, 0.0) - snr_at(100.0, 0.0) - 6.0206).abs() < 1e-3);
        assert_eq!(snr_at(100.0, 4.0), 6.0);
    }

    #[test]
    fn near_aircraft_are_heard_and_far_ones_are_not() {
        let msg = callsign_message(0x800001, "RUST1").unwrap();
        for seed in 0..200 {
            assert_eq!(judge(msg, &send(msg, snr_at(20.0, 0.0), seed)), Outcome::Heard);
            assert_ne!(judge(msg, &send(msg, snr_at(400.0, 0.0), seed)), Outcome::Heard);
        }
    }

    #[test]
    fn labels_show_what_was_sent() {
        assert_eq!(label(callsign_message(1, "KITE42").unwrap()), ("callsign", "KITE42".into()));
        assert_eq!(label(altitude_message(1, 31_000)), ("altitude", "31000 ft".into()));
        assert_eq!(label(speed_message(1, -430, 0)), ("speed", "430 kt".into()));
    }
}
