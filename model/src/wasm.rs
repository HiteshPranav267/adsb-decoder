//! Functions the web page can call. Only plain numbers cross the boundary.
//! Like `extern "C"` in C++: no name mangling, so JavaScript can find them by name.
//! The page draws things. All the maths stays in crc.rs and message.rs.

use crate::crc::{ADSB, Crc, TINY};
use crate::message::{self, FIELDS, ParseError};
use crate::payload;
use crate::experiment::{self, Counts};
use crate::receiver::{Event, Receiver};
use crate::signal::SAMPLE_RATE;
use crate::tower;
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
    sky_sent: u128,   // the last message sent by an aircraft in the sky view
    sky_got: u128,    // the bits the tower made of it (the same as sent if nothing came out)
}

/// Rust does not allow a plain global that anyone can change. A Mutex owns the data
/// and only hands it out through lock(), so it cannot be touched by accident.
static STATE: Mutex<State> =
    Mutex::new(State {
        typed: String::new(), crc: TINY, loaded: 0, current: 0, text: String::new(),
        samples: Vec::new(), start: 0.0, locked_at: -1,
        counts: Counts { trials: 0, preamble_found: 0, received: 0, wrong_accepted: 0, saved_by_format: 0 },
        sky_sent: 0, sky_got: 0,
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
    let link = tower::send(state.loaded, snr_db, seed);
    state.start = link.start;
    state.samples = link.samples;
    (state.locked_at, state.current) = match link.received {
        Some((start, msg, _)) => (start, msg),
        None => (-1, state.loaded),
    };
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

// ---------- the sky ----------

/// Build the next message of an aircraft: 0 is its callsign (typed with ui_type_char),
/// 1 its altitude in feet (a), 2 its speed towards east and north in knots (a, b).
/// Returns false if the callsign cannot be sent.
#[unsafe(no_mangle)]
pub extern "C" fn ui_sky_compose(kind: u32, icao: u32, a: i32, b: i32) -> bool {
    let mut state = STATE.lock().unwrap();
    let msg = match kind {
        0 => tower::callsign_message(icao, &state.typed),
        1 => Some(tower::altitude_message(icao, a)),
        _ => Some(tower::speed_message(icao, a, b)),
    };
    state.sky_sent = msg.unwrap_or(state.sky_sent);
    msg.is_some()
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_sky_snr(distance_km: f64, extra_noise_db: f64) -> f64 {
    tower::snr_at(distance_km, extra_noise_db)
}

/// Send it. Returns 0 for silence, 1 for thrown away, 2 for heard, 3 for heard wrongly.
#[unsafe(no_mangle)]
pub extern "C" fn ui_sky_send(snr_db: f64, seed: u32) -> u32 {
    let mut state = STATE.lock().unwrap();
    let link = tower::send(state.sky_sent, snr_db, seed);
    state.sky_got = link.received.map_or(state.sky_sent, |(_, msg, _)| msg);
    tower::judge(state.sky_sent, &link) as u32
}

#[unsafe(no_mangle)]
pub extern "C" fn ui_sky_wrong_bits() -> u32 {
    let state = STATE.lock().unwrap();
    (state.sky_sent ^ state.sky_got).count_ones()
}

/// Prepare what the received bits say: which label line, a tab, and the words.
#[unsafe(no_mangle)]
pub extern "C" fn ui_sky_label() -> usize {
    let mut state = STATE.lock().unwrap();
    let (line, words) = tower::label(state.sky_got);
    state.text = format!("{line}\t{words}");
    state.text.len()
}

/// Prepare the sent message as 28 hex digits, to take it apart on the other tabs. Sending
/// it there with the same strength and seed repeats exactly the same noise.
#[unsafe(no_mangle)]
pub extern "C" fn ui_sky_hex() -> usize {
    let mut state = STATE.lock().unwrap();
    state.text = format!("{:028X}", state.sky_sent);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn text() -> String {
        STATE.lock().unwrap().text.clone()
    }

    /// "Take it apart" must show the same bits the tower received a moment ago.
    /// One test only, because all these functions share one global state.
    #[test]
    fn taking_a_message_apart_repeats_the_same_noise() {
        let mut damaged = 0;
        for seed in 0..300 {
            assert!(ui_sky_compose(1, 0x800001, 31_000, 0));
            let outcome = ui_sky_send(6.0, seed);
            let wrong = ui_sky_wrong_bits();
            ui_sky_hex();
            ui_type_clear();
            text().chars().for_each(|ch| ui_type_char(ch as u32));
            assert_eq!(ui_load_typed(), 0);
            assert_eq!(ui_transmit(6.0, seed), outcome != 0);
            assert_eq!((1..=112).map(|bit| ui_was_flipped(bit)).sum::<u32>(), wrong);
            assert_eq!(outcome == 2, outcome != 0 && wrong == 0);
            damaged += (outcome == 1) as u32;
        }
        assert!(damaged > 0, "6 dB should damage some messages");
        ui_type_clear();
        "?".chars().for_each(|ch| ui_type_char(ch as u32));
        assert!(!ui_sky_compose(0, 1, 0, 0));
    }
}
