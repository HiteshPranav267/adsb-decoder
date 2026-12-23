//! ADS-B reference model, stage 1: split a message into fields and check its CRC.
//!
//! A whole message is 112 bits, so it fits in one `u128` (a built-in 128-bit
//! unsigned integer, which standard C++ does not have). The first bit on the air is
//! the most significant one, so in SystemVerilog terms this is `logic [111:0] msg`.

pub mod crc;
pub mod message;
pub mod wasm;
