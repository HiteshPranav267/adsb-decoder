//! Functions the web page can call. Only plain numbers cross the boundary.
//! Like `extern "C"` in C++: no name mangling, so JavaScript can find them by name.
//! The page draws things. All the maths stays in crc.rs and message.rs.

use crate::crc::{ADSB, Crc, TINY};
use crate::message::{self, FIELDS, ParseError};
use crate::payload;
use crate::experiment::{self, Counts, TRIAL_SAMPLES};
use crate::receiver::{Event, Receiver};
use crate::signal::{self, PREAMBLE_SAMPLES, Rng, SAMPLE_RATE};
use std::sync::Mutex;

struct State {
    typed: String, // hex text, sent one character at a time
    crc: Crc,      // which CRC is on screen: the tiny one or the real one
    loaded: u128,  // the bits as first loaded
    current: u128, // the bits after any flips
    text: String,  // the last text prepared for the page
    samples: Vec<u8>, // the last radio signal
    start: f64,       // where its message really begins
    locked_at: i32,   // where the receiver thinks it begins, or -1
    counts: Counts,   // the last batch of trials
}

/// Rust does not allow a plain global that anyone can change. A Mutex owns the data
/// and only hands it out through lock(), so it cannot be touched by accident.
static STATE: Mutex<State> =
    Mutex::new(State {
        typed: String::new(), crc: TINY, loaded: 0, current: 0, text: String::new(),
        samples: Vec::new(), start: 0.0, locked_at: -1,
        counts: Counts { trials: 0, preamble_found: 0, received: 0, wrong_accepted: 0, saved_by_format: 0 },
    });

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

// ---------- the radio ----------

/// Send the loaded message through noise and receive it. If 112 bits come out, they
/// replace the bits on screen. Returns whether that happened.
#[unsafe(no_mangle)]
pub extern "C" fn ui_transmit(snr_db: f64, seed: u32) -> bool {
    let mut state = STATE.lock().unwrap();
    let mut rng = Rng(seed as u64);
    state.start = 32.0 + 128.0 * rng.uniform();
    state.samples = signal::transmit(state.loaded, state.start, TRIAL_SAMPLES, snr_db, &mut rng);
    state.current = state.loaded;
    state.locked_at = -1;

    let mut candidate = -1;
    for event in Receiver::new().push_all(&state.samples) {
        match event {
            Event::Preamble { at, .. } => candidate = at as i32 + 1 - PREAMBLE_SAMPLES as i32,
            Event::Message { msg, .. } => {
                state.current = msg;
                state.locked_at = candidate;
            }
        }
    }
    state.locked_at >= 0
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_samples_address() -> *const u8 {
    STATE.lock().unwrap().samples.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_samples_length() -> usize {
    STATE.lock().unwrap().samples.len()
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_true_start() -> f64 {
    STATE.lock().unwrap().start
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_locked_at() -> i32 {
    STATE.lock().unwrap().locked_at
}

/// Prepare the detector's two sides, 5 x on and 2 x total, for every sample. One line each.
#[unsafe(no_mangle)]
pub extern "C" fn ui_detector_trace() -> usize {
    let mut state = STATE.lock().unwrap();
    let mut receiver = Receiver::new();
    let mut text = String::new();
    for &sample in &state.samples {
        let started = matches!(receiver.push(sample), Some(Event::Preamble { .. })) as u32;
        let now = receiver.registers();
        text += &format!("{}\t{}\t{started}\n", 5 * now.on, 2 * now.total);
    }
    state.text = text;
    state.text.len()
}

/// Prepare the register values just after one sample, separated by tabs.
#[unsafe(no_mangle)]
pub extern "C" fn ui_registers(sample: usize) -> usize {
    let mut state = STATE.lock().unwrap();
    let mut receiver = Receiver::new();
    let mut last = None;
    for &value in state.samples.iter().take(sample + 1) {
        last = receiver.push(value);
    }
    let now = receiver.registers();
    let event = match last {
        Some(Event::Preamble { .. }) => "start",
        Some(Event::Message { .. }) => "done",
        None => "",
    };
    state.text = format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:06X}\t{event}", now.on, now.total, now.blind,
        now.busy, now.best, now.bits, now.balance, now.remainder);
    state.text.len()
}

// ---------- many trials ----------

#[unsafe(no_mangle)]
pub extern "C" fn ui_run_trials(snr_db: f64, trials: u32, seed: u32) {
    STATE.lock().unwrap().counts = experiment::run(snr_db, trials, seed as u64);
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_trials_found() -> u32 {
    STATE.lock().unwrap().counts.preamble_found
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_trials_received() -> u32 {
    STATE.lock().unwrap().counts.received
}

/// How many preambles the receiver imagines in this much empty noise.
#[unsafe(no_mangle)]
pub extern "C" fn ui_false_preambles(seconds: u32, seed: u32) -> u32 {
    experiment::run_noise(seconds as u64 * SAMPLE_RATE as u64, seed as u64).0
}
