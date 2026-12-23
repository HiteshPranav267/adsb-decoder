//! Functions the web page can call. Only plain numbers cross the boundary.
//! Like `extern "C"` in C++: no name mangling, so JavaScript can find them by name.
//! The page draws things. All the maths stays in crc.rs and message.rs.

use crate::crc::{ADSB, Crc, TINY};
use crate::message::{self, FIELDS, ParseError};
use crate::payload;
use std::sync::Mutex;

struct State {
    typed: String, // hex text, sent one character at a time
    crc: Crc,      // which CRC is on screen: the tiny one or the real one
    loaded: u128,  // the bits as first loaded
    current: u128, // the bits after any flips
    text: String,  // the last text prepared for the page
}

/// Rust does not allow a plain global that anyone can change. A Mutex owns the data
/// and only hands it out through lock(), so it cannot be touched by accident.
static STATE: Mutex<State> =
    Mutex::new(State { typed: String::new(), crc: TINY, loaded: 0, current: 0, text: String::new() });

/// Text cannot cross the boundary directly. Rust keeps the string, and the page reads
/// its bytes out of WebAssembly memory using this address and the returned length.
#[unsafe(no_mangle)]
pub extern "C" fn ui_text_address() -> *const u8 {
    STATE.lock().unwrap().text.as_ptr()
}

/// Prepare the summary line. Returns its length in bytes.
#[unsafe(no_mangle)]
pub extern "C" fn ui_headline() -> usize {
    let mut state = STATE.lock().unwrap();
    state.text = payload::headline(state.current);
    state.text.len()
}

/// Prepare the working, one line per field with tabs between the columns.
#[unsafe(no_mangle)]
pub extern "C" fn ui_explain() -> usize {
    let mut state = STATE.lock().unwrap();
    let mut text = String::new();
    for row in payload::explain(state.current) {
        let first = format!("{}\t{}\t{}", row.start, row.len, row.name);
        text += &format!("{first}\t{}\n", row.meaning);
    }
    state.text = text;
    state.text.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_type_clear() {
    STATE.lock().unwrap().typed.clear();
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_type_char(code: u32) {
    let ch = char::from_u32(code).unwrap_or('?');
    STATE.lock().unwrap().typed.push(ch);
}

/// Load the typed text. Returns 0 if it worked, 1 for a bad character (the detail is
/// its position) or 2 for a wrong length (the detail is the length found).
/// The kind is in the upper half of the result and the detail in the lower half.
#[unsafe(no_mangle)]
pub extern "C" fn ui_load_typed() -> u32 {
    let mut state = STATE.lock().unwrap();
    let (kind, detail) = match message::parse_hex(&state.typed) {
        Ok(msg) => {
            state.crc = ADSB;
            state.loaded = msg;
            state.current = msg;
            (0, 0)
        }
        Err(ParseError::NotHex { position }) => (1, position),
        Err(ParseError::WrongLength { found }) => (2, found),
    };
    kind << 16 | detail.min(0xFFFF) as u32
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_load_tiny() {
    let mut state = STATE.lock().unwrap();
    state.crc = TINY;
    state.loaded = TINY.append_parity(0b1001);
    state.current = state.loaded;
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_total_bits() -> u32 {
    STATE.lock().unwrap().crc.total_bits
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_steps() -> u32 {
    STATE.lock().unwrap().crc.data_bits()
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_bit(position: u32) -> u32 {
    let state = STATE.lock().unwrap();
    state.crc.bit(state.current, position)
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_was_flipped(position: u32) -> u32 {
    let state = STATE.lock().unwrap();
    state.crc.bit(state.current ^ state.loaded, position)
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_flip(position: u32) {
    let mut state = STATE.lock().unwrap();
    state.current ^= 1 << (state.crc.total_bits - position);
}

/// Damage the message with a copy of the generator, which the CRC cannot see.
#[unsafe(no_mangle)]
pub extern "C" fn ui_flip_generator(step: u32) {
    let mut state = STATE.lock().unwrap();
    state.current ^= state.crc.generator_at(step);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_undo_flips() {
    let mut state = STATE.lock().unwrap();
    state.current = state.loaded;
}

/// A 64-bit result arrives in JavaScript as a BigInt.
#[unsafe(no_mangle)]
pub extern "C" fn ui_field_value(field: usize) -> u64 {
    FIELDS[field].extract(STATE.lock().unwrap().current)
}

/// Which field owns a bit. Searches backwards so TC wins over ME.
#[unsafe(no_mangle)]
pub extern "C" fn ui_field_of_bit(position: u32) -> usize {
    FIELDS.iter().rposition(|f| f.contains(position)).unwrap()
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_is_adsb() -> bool {
    message::is_adsb(STATE.lock().unwrap().current)
}

/// One bit of the working value after `steps` steps of the division.
#[unsafe(no_mangle)]
pub extern "C" fn ui_work_bit(steps: u32, position: u32) -> u32 {
    let state = STATE.lock().unwrap();
    state.crc.bit(state.crc.divide(state.current, steps), position)
}

/// One bit of the generator when it is lined up for `step`.
#[unsafe(no_mangle)]
pub extern "C" fn ui_generator_bit(step: u32, position: u32) -> u32 {
    let state = STATE.lock().unwrap();
    state.crc.bit(state.crc.generator_at(step), position)
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_partial_remainder(steps: u32) -> u32 {
    let state = STATE.lock().unwrap();
    state.crc.partial_remainder(state.current, steps)
}
