//! Stage 3: turn a message into the noisy samples a receiver would see.
//!
//! The chain is: pulses -> add noise -> take the magnitude -> round to 8 bits.

/// 8 million samples a second, so 8 samples per bit.
pub const SAMPLE_RATE: usize = 8_000_000;
/// A "chip" is half a microsecond, the length of one pulse.
pub const SAMPLES_PER_CHIP: usize = 4;
/// The preamble as 16 chips: pulses at 0, 1.0, 3.5 and 4.5 microseconds.
pub const PREAMBLE: u16 = 0b1010_0001_0100_0000;
pub const PREAMBLE_SAMPLES: usize = 16 * SAMPLES_PER_CHIP;
pub const FRAME_CHIPS: usize = 16 + 2 * 112;
pub const FRAME_SAMPLES: usize = FRAME_CHIPS * SAMPLES_PER_CHIP;

/// Noise strength in steps of the 8-bit converter, for each of its two directions.
/// The noise level is fixed and the signal gets stronger or weaker around it.
pub const NOISE_SIGMA: f64 = 12.0;

/// A small random number generator (SplitMix64). The same seed always gives the same
/// numbers, so every run can be repeated exactly.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        // wrapping_ means "let it overflow". Plain + would stop a debug build.
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ z >> 30).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ z >> 27).wrapping_mul(0x94D049BB133111EB);
        z ^ z >> 31
    }

    /// Evenly spread over 0 <= x < 1, using the top 53 bits.
    pub fn uniform(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Two independent bell-curve values with standard deviation 1 (Box-Muller).
    pub fn gaussian_pair(&mut self) -> (f64, f64) {
        let radius = (-2.0 * (1.0 - self.uniform()).ln()).sqrt(); // 1 - x is never 0
        let (sin, cos) = (std::f64::consts::TAU * self.uniform()).sin_cos();
        (radius * cos, radius * sin)
    }
}

/// Which chips have a pulse. A 1 bit is pulse then gap, and a 0 bit is gap then pulse.
pub fn chips(msg: u128) -> [bool; FRAME_CHIPS] {
    let mut out = [false; FRAME_CHIPS];
    for i in 0..16 {
        out[i] = PREAMBLE >> (15 - i) & 1 == 1;
    }
    for i in 0..112 {
        let bit = msg >> (111 - i) & 1 == 1;
        out[16 + 2 * i] = bit;
        out[17 + 2 * i] = !bit;
    }
    out
}

/// How much of one sample is covered by pulses, from 0 to 1. `from` is where the sample
/// begins, counted in samples from the start of the message. It need not be a whole number.
fn coverage(chips: &[bool; FRAME_CHIPS], from: f64) -> f64 {
    let level = |chip: f64| {
        let inside = chip >= 0.0 && chip < FRAME_CHIPS as f64;
        if inside && chips[chip as usize] { 1.0 } else { 0.0 }
    };
    let per_chip = SAMPLES_PER_CHIP as f64;
    let first = (from / per_chip).floor();
    let last = ((from + 1.0) / per_chip).floor();
    let edge = last * per_chip; // where the second chip begins, if the sample touches two
    if first == last { level(first) } else { level(first) * (edge - from) + level(last) * (from + 1.0 - edge) }
}

/// Pulse height for a given signal-to-noise ratio.
///
/// SNR = pulse power / noise power = A^2 / (2 sigma^2), measured while a pulse is on,
/// with all the noise in the 8 MHz sampled band counted. In dB it is 10 log10 of that.
pub fn amplitude(snr_db: f64) -> f64 {
    NOISE_SIGMA * (2.0 * 10f64.powf(snr_db / 10.0)).sqrt()
}

/// Add noise and convert to 8 bits. The noise has two directions (I and Q) and the
/// magnitude is what is left after removing the carrier. The carrier's phase does not
/// matter, because this noise is equally strong in every direction.
pub fn receive_level(level: f64, rng: &mut Rng) -> u8 {
    let (i, q) = rng.gaussian_pair();
    let (i, q) = (level + NOISE_SIGMA * i, NOISE_SIGMA * q);
    (i * i + q * q).sqrt().round().min(255.0) as u8
}

/// `count` samples holding one message that starts at `start`, noise everywhere else.
pub fn transmit(msg: u128, start: f64, count: usize, snr_db: f64, rng: &mut Rng) -> Vec<u8> {
    let chips = chips(msg);
    let height = amplitude(snr_db);
    (0..count)
        .map(|k| receive_level(height * coverage(&chips, k as f64 - start), rng))
        .collect()
}

pub fn noise(count: usize, rng: &mut Rng) -> Vec<u8> {
    (0..count).map(|_| receive_level(0.0, rng)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generator_matches_published_values() {
        // First outputs for seed 1234567, from the SplitMix64 page on Rosetta Code.
        let mut rng = Rng(1234567);
        assert_eq!(rng.next(), 6457827717110365317);
        assert_eq!(rng.next(), 3203168211198807973);
    }

    #[test]
    fn preamble_pulses_are_where_the_standard_puts_them() {
        let chips = chips(0);
        let starts: Vec<f64> = (0..16).filter(|&i| chips[i]).map(|i| i as f64 * 0.5).collect();
        assert_eq!(starts, [0.0, 1.0, 3.5, 4.5]); // microseconds
    }

    #[test]
    fn a_shifted_pulse_splits_across_two_samples() {
        let chips = chips(0); // the first pulse covers samples 0 to 4
        assert_eq!(coverage(&chips, -0.25), 0.75);
        assert_eq!(coverage(&chips, 1.0), 1.0);
        assert_eq!(coverage(&chips, 3.75), 0.25);
        assert_eq!(coverage(&chips, -5.0), 0.0);
        assert_eq!(coverage(&chips, FRAME_SAMPLES as f64 + 1.0), 0.0);
    }

    /// The textbook chance that a noise sample beats a pulse sample is exp(-SNR/2) / 2
    /// (non-coherent detection of two orthogonal signals). This checks the SNR
    /// definition, the noise and the rounding together.
    #[test]
    fn noise_matches_the_textbook_error_formula() {
        for (snr_db, seed) in [(0.0, 1), (3.0, 2), (6.0, 3)] {
            let mut rng = Rng(seed);
            let trials = 400_000;
            let mut wrong = 0.0;
            for _ in 0..trials {
                let pulse = receive_level(amplitude(snr_db), &mut rng);
                let gap = receive_level(0.0, &mut rng);
                wrong += if gap > pulse { 1.0 } else if gap == pulse { 0.5 } else { 0.0 };
            }
            let expected = 0.5 * (-0.5 * 10f64.powf(snr_db / 10.0)).exp();
            let spread = (expected * (1.0 - expected) / trials as f64).sqrt();
            let measured = wrong / trials as f64;
            assert!((measured - expected).abs() < 5.0 * spread, "{snr_db} dB: {measured} vs {expected}");
        }
    }
}
