//! Stage 3: find a message in a stream of samples and recover its bits.
//!
//! Everything is integer arithmetic on 8-bit samples, one sample at a time, so the
//! hardware can do exactly the same thing. This version adds everything up afresh for
//! each sample to stay easy to read. The SystemVerilog keeps running totals.

use crate::crc::ADSB;
use crate::signal::{PREAMBLE, PREAMBLE_SAMPLES, SAMPLES_PER_CHIP};

/// What the receiver reports. `at` is the number of the sample that completed it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Preamble { at: u64, score: u32 },
    Message { at: u64, msg: u128, remainder: u32 },
}

#[derive(Default)]
pub struct Registers {
    pub on: u32,
    pub total: u32,
    pub blind: usize,
    pub busy: bool,
    pub best: u32,      // score of the preamble that started this message
    pub bits: u32,      // bits finished
    pub balance: i32,   // first half minus second half of the current bit
    pub remainder: u32, // CRC register
}

/// How long after a start the timing may still slide to a slightly better position.
const SETTLING_SAMPLES: usize = 4;

/// A message being received.
struct Reception {
    score: u32,        // how strongly its preamble matched
    msg: u128,         // the bits so far
    bits: u32,         // how many
    phase: usize,      // which of the 8 samples of a bit comes next
    halves: [u32; 2],  // energy in the first and second half of the bit
}

impl Reception {
    fn samples_taken(&self) -> usize {
        self.bits as usize * 2 * SAMPLES_PER_CHIP + self.phase
    }
}

pub struct Receiver {
    window: [u8; PREAMBLE_SAMPLES], // the newest 64 samples, newest last
    count: u64,
    current: Option<Reception>,
    blind: usize, // samples to wait before looking for a preamble again
}

/// Add up the samples where the preamble has pulses, and the whole window.
pub fn preamble_sums(window: &[u8; PREAMBLE_SAMPLES]) -> (u32, u32) {
    let (mut on, mut total) = (0, 0);
    for (i, &sample) in window.iter().enumerate() {
        total += sample as u32;
        if PREAMBLE >> (15 - i / SAMPLES_PER_CHIP) & 1 == 1 {
            on += sample as u32;
        }
    }
    (on, total)
}

/// The preamble test. There are 16 "on" samples and 48 "off" samples, and we ask for
///     average(on) > 2 x average(off)
/// Multiply out the averages and it becomes 5 on > 2 total, with no division.
/// Comparing with the surroundings makes it work at any signal strength.
///
/// The score is 3 on - off = 4 on - total. It peaks when the window lines up exactly.
pub fn preamble_score(on: u32, total: u32) -> Option<u32> {
    if 5 * on > 2 * total { Some(4 * on - total) } else { None }
}

impl Receiver {
    pub fn new() -> Self {
        Receiver { window: [0; PREAMBLE_SAMPLES], count: 0, current: None, blind: 0 }
    }

    /// Take one sample. At most one thing can happen per sample.
    pub fn push(&mut self, sample: u8) -> Option<Event> {
        let at = self.count;
        self.count += 1;
        self.window.copy_within(1.., 0); // shift everything along by one
        self.window[PREAMBLE_SAMPLES - 1] = sample;

        // A better preamble may replace the current one, for two different reasons:
        //  - in the first few samples, to slide from "nearly lined up" to the best position
        //  - later, so that a real message can replace a false start caused by noise. This
        //    needs a clearly better score (1.5 times), because data bits can look like a
        //    preamble too. At best they reach 2/3 of the score of a perfect one.
        // Just after a message, the window still holds its last bits. Those bits followed by
        // silence can look like a strong preamble, so wait until they have moved out.
        let (on, total) = preamble_sums(&self.window);
        if self.blind > 0 {
            self.blind -= 1;
        } else if let Some(score) = preamble_score(on, total) {
            let better = match &self.current {
                None => true,
                Some(r) if r.samples_taken() < SETTLING_SAMPLES => score > r.score,
                Some(r) => 2 * score > 3 * r.score,
            };
            if better {
                self.current = Some(Reception { score, msg: 0, bits: 0, phase: 0, halves: [0, 0] });
                return Some(Event::Preamble { at, score });
            }
        }

        // Otherwise the sample belongs to the message being received, if there is one.
        let reception = self.current.as_mut()?; // leaves the function if None
        reception.halves[reception.phase / SAMPLES_PER_CHIP] += sample as u32;
        reception.phase += 1;
        if reception.phase < 2 * SAMPLES_PER_CHIP {
            return None;
        }
        // The bit is complete. More energy in the first half means 1.
        let bit = reception.halves[0] > reception.halves[1];
        reception.msg = reception.msg << 1 | bit as u128;
        reception.bits += 1;
        reception.phase = 0;
        reception.halves = [0, 0];
        if reception.bits < 112 {
            return None;
        }
        let msg = reception.msg;
        self.current = None;
        self.blind = PREAMBLE_SAMPLES - 1;
        Some(Event::Message { at, msg, remainder: ADSB.remainder(msg) })
    }

    /// The values the hardware registers would hold now, for the page.
    pub fn registers(&self) -> Registers {
        let (on, total) = preamble_sums(&self.window);
        let mut now = Registers { on, total, blind: self.blind, ..Default::default() };
        if let Some(reception) = &self.current {
            now.busy = true;
            now.best = reception.score;
            now.bits = reception.bits;
            now.balance = reception.halves[0] as i32 - reception.halves[1] as i32;
            now.remainder = (0..reception.bits).rev()
                .fold(0, |register, i| ADSB.serial_step(register, (reception.msg >> i) as u32 & 1));
        }
        now
    }

    pub fn push_all(&mut self, samples: &[u8]) -> Vec<Event> {
        samples.iter().filter_map(|&sample| self.push(sample)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::{Rng, transmit};

    const KNOWN_GOOD: u128 = 0x8D4840D6202CC371C32CE0576098;

    #[test]
    fn a_perfect_preamble_scores_as_worked_in_the_notes() {
        let mut window = [0u8; 64];
        for i in 0..64 {
            window[i] = if PREAMBLE >> (15 - i / 4) & 1 == 1 { 100 } else { 10 };
        }
        assert_eq!(preamble_sums(&window), (1600, 2080));
        assert_eq!(preamble_score(1600, 2080), Some(4320));
        assert_eq!(preamble_score(0, 0), None); // silence is not a preamble
        assert_eq!(preamble_score(200, 500), None); // exactly at the limit does not count
    }

    #[test]
    fn a_strong_signal_is_recovered_at_every_sub_sample_offset() {
        for step in 0..16 {
            let start = 100.0 + step as f64 / 16.0;
            let samples = transmit(KNOWN_GOOD, start, 1200, 20.0, &mut Rng(step));
            let events = Receiver::new().push_all(&samples);
            let found = events.iter().any(|event| matches!(event,
                Event::Message { msg: KNOWN_GOOD, remainder: 0, .. }));
            assert!(found, "offset {start}: {events:?}");
        }
    }

    /// The first version of this receiver lost about 1 strong message in 70, because the end
    /// of one message was mistaken for the start of another.
    #[test]
    fn the_end_of_a_message_is_not_mistaken_for_a_preamble() {
        // The parity ends in 1,1,0,0,0: pulses in the right chips, then silence.
        let tail = (0..1u128 << 24).map(|data| ADSB.append_parity(17 << 83 | data))
            .find(|msg| msg & 0x1F == 0b11000).unwrap();
        let mut samples = transmit(tail, 0.0, 960 + 40, 20.0, &mut Rng(1));
        samples.extend(transmit(KNOWN_GOOD, 0.5, 1000, 20.0, &mut Rng(2)));
        let good = Receiver::new().push_all(&samples).iter()
            .filter(|event| matches!(event, Event::Message { remainder: 0, .. })).count();
        assert_eq!(good, 2);
    }

    /// The very next sample after a message may already be the next message.
    #[test]
    fn back_to_back_messages_are_both_received() {
        let mut samples = transmit(KNOWN_GOOD, 0.0, 960, 20.0, &mut Rng(1));
        samples.extend(transmit(KNOWN_GOOD, 0.0, 960, 20.0, &mut Rng(2)));
        let good = Receiver::new().push_all(&samples).iter()
            .filter(|event| matches!(event, Event::Message { remainder: 0, .. })).count();
        assert_eq!(good, 2);
    }

    #[test]
    fn a_strong_message_replaces_a_weak_false_start() {
        let mut receiver = Receiver::new();
        receiver.current = Some(Reception { score: 1, msg: 0, bits: 50, phase: 3, halves: [9, 9] });
        let events = receiver.push_all(&transmit(KNOWN_GOOD, 100.0, 1200, 20.0, &mut Rng(1)));
        assert!(events.iter().any(|e| matches!(e, Event::Message { msg: KNOWN_GOOD, .. })));
    }
}
