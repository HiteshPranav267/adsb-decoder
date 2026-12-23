//! Stage 6: count how often reception works, over many random messages.

use crate::crc::ADSB;
use crate::message::accept;
use crate::receiver::{Event, Receiver};
use crate::signal::{PREAMBLE_SAMPLES, Rng, transmit};

/// Each trial is 144 microseconds of samples with one message somewhere inside.
pub const TRIAL_SAMPLES: usize = 1152;
/// A preamble counts as found if it is within half a chip of the true position.
pub const TOLERANCE: f64 = 2.0;

pub struct Trial {
    pub sent: u128,
    pub start: f64, // where the message begins, in samples, usually not a whole number
    pub samples: Vec<u8>,
}

/// A random DF 17 message with a correct CRC, at a random time.
pub fn random_trial(snr_db: f64, rng: &mut Rng) -> Trial {
    let random = (rng.next() as u128) << 64 | rng.next() as u128;
    let sent = ADSB.append_parity(17 << 83 | random & ((1 << 83) - 1));
    let start = 32.0 + 128.0 * rng.uniform();
    Trial { sent, start, samples: transmit(sent, start, TRIAL_SAMPLES, snr_db, rng) }
}

/// True if this detection lines up with a message that begins at `start`.
pub fn is_on_time(at: u64, start: f64) -> bool {
    let window_start = at as f64 + 1.0 - PREAMBLE_SAMPLES as f64;
    (window_start - start).abs() <= TOLERANCE
}

#[derive(Clone, Copy, Debug, Default, PartialEq)] // Default: start all counters at 0
pub struct Counts {
    pub trials: u32,
    pub preamble_found: u32,
    pub received: u32,       // accepted, and every bit is right
    pub wrong_accepted: u32, // accepted, but some bit is wrong
    pub saved_by_format: u32, // wrong, passed the CRC, rejected because it is not DF 17 or 18
}

impl Counts {
    /// Add the result of one trial. `base` is the number of its first sample.
    pub fn add(&mut self, trial: &Trial, base: u64, events: &[Event]) {
        let mut found = false;
        for event in events {
            match *event {
                Event::Preamble { at, .. } => found |= is_on_time(at - base, trial.start),
                Event::Message { msg, remainder, .. } if accept(msg, remainder) => {
                    if msg == trial.sent { self.received += 1 } else { self.wrong_accepted += 1 }
                }
                Event::Message { remainder: 0, .. } => self.saved_by_format += 1,
                Event::Message { .. } => {} // the CRC failed, so it is thrown away
            }
        }
        self.trials += 1;
        self.preamble_found += found as u32;
    }
}

/// Run trials one after another through one receiver, as a continuous stream.
pub fn run(snr_db: f64, trials: u32, seed: u64) -> Counts {
    let mut rng = Rng(seed);
    let mut receiver = Receiver::new();
    let mut counts = Counts::default();
    for i in 0..trials as u64 {
        let trial = random_trial(snr_db, &mut rng);
        let events = receiver.push_all(&trial.samples);
        counts.add(&trial, i * TRIAL_SAMPLES as u64, &events);
    }
    counts
}

/// What an empty channel produces: (false preambles, full messages, CRC passes).
pub fn run_noise(samples: u64, seed: u64) -> (u32, u32, u32) {
    let mut rng = Rng(seed);
    let mut receiver = Receiver::new();
    let (mut preambles, mut messages, mut passes) = (0, 0, 0);
    for _ in 0..samples {
        match receiver.push(crate::signal::receive_level(0.0, &mut rng)) {
            Some(Event::Preamble { .. }) => preambles += 1,
            Some(Event::Message { remainder, .. }) => {
                messages += 1;
                passes += (remainder == 0) as u32;
            }
            None => {}
        }
    }
    (preambles, messages, passes)
}

/// 95% Wilson interval for `hits` out of `trials`. Unlike "p plus or minus error", it
/// still gives a sensible range when the count is 0 or everything.
pub fn wilson(hits: u32, trials: u32) -> (f64, f64) {
    let (n, z) = (trials as f64, 1.96);
    let p = hits as f64 / n;
    let centre = p + z * z / (2.0 * n);
    let spread = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt();
    let scale = 1.0 + z * z / n;
    (((centre - spread) / scale).max(0.0), ((centre + spread) / scale).min(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wilson_example_from_the_notes() {
        let (low, high) = wilson(8, 10);
        assert_eq!(format!("{low:.3} {high:.3}"), "0.490 0.943");
        assert_eq!(wilson(0, 100).0, 0.0);
        assert!(wilson(100, 100).1 > 0.999_999); // 1, give or take rounding
    }

    #[test]
    fn same_seed_gives_same_counts() {
        assert_eq!(run(5.0, 50, 7), run(5.0, 50, 7));
        assert_ne!(random_trial(5.0, &mut Rng(1)).samples, random_trial(5.0, &mut Rng(2)).samples);
    }

    /// An earlier rule let data bits interrupt a message, and only 93% arrived here.
    #[test]
    fn data_bits_do_not_interrupt_a_message() {
        let counts = run(9.0, 1000, 9);
        assert!(counts.received >= 980, "{counts:?}");
    }

    #[test]
    fn strong_signals_always_arrive_and_buried_ones_never_do() {
        let strong = run(18.0, 200, 1);
        assert_eq!((strong.preamble_found, strong.received), (200, 200));
        assert_eq!(run(-10.0, 200, 1).received, 0);
    }
}
