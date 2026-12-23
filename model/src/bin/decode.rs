//! Command line version: cargo run --bin decode -- 8D4840D6202CC371C32CE0576098

use adsb::{crc::ADSB, message, payload};
use std::process::ExitCode;

fn main() -> ExitCode {
    // args().nth(0) is the program itself, as with argv[0] in C++.
    let Some(text) = std::env::args().nth(1) else {
        eprintln!("usage: decode <28 hex digits>");
        return ExitCode::from(2);
    };
    let msg = match message::parse_hex(&text) {
        Ok(msg) => msg,
        Err(reason) => {
            eprintln!("bad message: {reason}");
            return ExitCode::from(2);
        }
    };

    for field in message::FIELDS {
        let value = field.extract(msg);
        println!("{:<26} bits {:>2}-{:<3}  {value} (hex {value:X})",
            field.name, field.start, field.start + field.len - 1);
    }
    if !message::is_adsb(msg) {
        println!("note: not DF 17 or 18, so this CRC check may not apply");
    }

    let remainder = ADSB.remainder(msg);
    println!("CRC remainder {remainder:06X}: {}", if remainder == 0 { "pass" } else { "FAIL" });
    if remainder == 0 && message::is_adsb(msg) {
        println!("\n{}", payload::headline(msg));
        for row in payload::explain(msg) {
            println!("  bits {:>2}-{:<3} {:<20} {:>5}  {}", row.start, row.start + row.len - 1,
                row.name, raw_text(msg, &row), row.meaning);
        }
    }
    if remainder == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// The raw number, unless the field is too wide to mean anything as one.
fn raw_text(msg: u128, row: &payload::Row) -> String {
    if row.len > 12 { "-".into() } else { payload::bits(msg, row.start, row.len).to_string() }
}
