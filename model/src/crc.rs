//! CRC by long division, where every subtraction is an XOR (no carries or borrows).

/// The sizes and generator that define one CRC.
/// `derive` asks the compiler to write the copy and print code for us.
#[derive(Clone, Copy, Debug)]
pub struct Crc {
    pub generator: u128,  // has parity_bits + 1 bits, and its top bit is always 1
    pub total_bits: u32,  // data and parity together
    pub parity_bits: u32, // the size of the remainder
}

/// The real one: 88 data bits, then 24 parity bits.
pub const ADSB: Crc = Crc { generator: 0x1FFF409, total_bits: 112, parity_bits: 24 };

/// A tiny one to work by hand: 4 data bits, then 3 parity bits, generator 1011.
pub const TINY: Crc = Crc { generator: 0b1011, total_bits: 7, parity_bits: 3 };

// `impl` holds the methods of a struct. `&self` is like a const member function.
impl Crc {
    /// Number of data bits. This is also the number of division steps.
    pub fn data_bits(&self) -> u32 {
        self.total_bits - self.parity_bits
    }

    /// Read one bit. Position 1 is the leftmost bit, as in the ADS-B documents.
    pub fn bit(&self, value: u128, position: u32) -> u32 {
        (value >> (self.total_bits - position) & 1) as u32
    }

    /// The generator, slid along so its top bit sits under bit `step` (1, 2, 3, ...).
    pub fn generator_at(&self, step: u32) -> u128 {
        self.generator << (self.data_bits() - step)
    }

    /// Do the first `steps` steps of the long division and return what is left.
    pub fn divide(&self, value: u128, steps: u32) -> u128 {
        let mut work = value; // variables are read-only unless marked `mut`
        for step in 1..=steps.min(self.data_bits()) {
            // A 1 here has to be cancelled. A 0 is already gone, so skip it.
            if self.bit(work, step) == 1 {
                work ^= self.generator_at(step);
            }
        }
        work
    }

    /// The parity_bits-wide group just right of the last position handled.
    /// After the final step this group is the remainder.
    pub fn partial_remainder(&self, value: u128, steps: u32) -> u32 {
        let steps = steps.min(self.data_bits());
        let mask = (1 << self.parity_bits) - 1;
        (self.divide(value, steps) >> (self.data_bits() - steps) & mask) as u32
    }

    /// 0 means the check passed.
    pub fn remainder(&self, value: u128) -> u32 {
        self.partial_remainder(value, self.data_bits())
    }

    /// The same division done the way the hardware does it: keep only the remainder so far,
    /// shift one bit in, and XOR the generator when a 1 falls off the top.
    pub fn serial_step(&self, register: u32, bit: u32) -> u32 {
        let shifted = register << 1 | bit;
        let falls_off = register >> (self.parity_bits - 1) & 1 == 1;
        // The generator's own top bit cancels the bit that fell off.
        if falls_off { shifted ^ self.generator as u32 } else { shifted }
    }

    /// What a transmitter does: put zeros after the data, divide, and send the
    /// remainder in place of the zeros.
    pub fn append_parity(&self, data: u128) -> u128 {
        let with_zeros = data << self.parity_bits;
        // The last line has no semicolon, so it is the return value.
        with_zeros | self.remainder(with_zeros) as u128
    }
}

#[cfg(test)] // compiled only for `cargo test`
mod tests {
    use super::*;

    const KNOWN_GOOD: u128 = 0x8D4840D6202CC371C32CE0576098;
    const SECOND: u128 = 0x8D406B902015A678D4D220AA4BDA;

    #[test]
    fn tiny_example_matches_the_hand_working_in_the_notes() {
        assert_eq!(TINY.divide(0b1001000, 1), 0b0010000); // leading 1: XOR
        assert_eq!(TINY.divide(0b1001000, 2), 0b0010000); // leading 0: skip
        assert_eq!(TINY.divide(0b1001000, 3), 0b0000110); // leading 1: XOR
        assert_eq!(TINY.divide(0b1001000, 4), 0b0000110); // leading 0: skip
        assert_eq!(TINY.append_parity(0b1001), 0b1001110);
        assert_eq!(TINY.remainder(0b1001110), 0);
    }

    #[test]
    fn real_message_matches_the_hand_working_in_the_notes() {
        assert_eq!(ADSB.partial_remainder(KNOWN_GOOD, 0), 0x8D4840);
        assert_eq!(ADSB.partial_remainder(KNOWN_GOOD, 1), 0xE56488);
        assert_eq!(ADSB.partial_remainder(KNOWN_GOOD, 2), 0x353D18);
        assert_eq!(ADSB.partial_remainder(KNOWN_GOOD, 3), 0x6A7A30);
    }

    #[test]
    fn known_messages_leave_remainder_zero() {
        assert_eq!(ADSB.remainder(KNOWN_GOOD), 0);
        assert_eq!(ADSB.remainder(SECOND), 0);
    }

    #[test]
    fn rebuilds_the_parity_of_known_messages() {
        assert_eq!(ADSB.append_parity(KNOWN_GOOD >> 24), KNOWN_GOOD);
        assert_eq!(ADSB.append_parity(SECOND >> 24), SECOND);
    }

    #[test]
    fn the_serial_version_gives_every_partial_remainder() {
        for (crc, msg) in [(TINY, 0b1001110), (ADSB, KNOWN_GOOD), (ADSB, KNOWN_GOOD ^ 1 << 60)] {
            let mut register = 0;
            for position in 1..=crc.total_bits {
                register = crc.serial_step(register, crc.bit(msg, position));
                if position >= crc.parity_bits {
                    assert_eq!(register, crc.partial_remainder(msg, position - crc.parity_bits));
                }
            }
            assert_eq!(register, crc.remainder(msg));
        }
    }

    #[test]
    fn every_single_bit_flip_is_caught() {
        for i in 0..112 {
            assert_ne!(ADSB.remainder(KNOWN_GOOD ^ 1 << i), 0, "missed bit {i}");
        }
    }

    #[test]
    fn every_pair_of_bit_flips_is_caught() {
        let mut pairs = 0;
        for i in 0..112 {
            for j in 0..i {
                assert_ne!(ADSB.remainder(KNOWN_GOOD ^ 1 << i ^ 1 << j), 0, "missed {i},{j}");
                pairs += 1;
            }
        }
        assert_eq!(pairs, 112 * 111 / 2);
    }

    /// A CRC is not perfect. Damage shaped exactly like the generator is invisible.
    #[test]
    fn damage_shaped_like_the_generator_is_missed() {
        for step in 1..=88 {
            assert_eq!(ADSB.remainder(KNOWN_GOOD ^ ADSB.generator_at(step)), 0);
        }
    }
}
