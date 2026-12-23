//! Stage 5: compare the hardware with the Rust receiver on the same samples.
//!
//!   cosim make DIR [N]  write the sample files, one byte per sample. N is the number of
//!                       messages per noise level (500 if left out). The seeds are those of
//!                       the stage 6 sweep, so N = 10000 gives exactly the samples behind
//!                       the chart.
//!   cosim compare DIR   run the Rust receiver on them and compare with the events the
//!                       hardware simulation wrote. Every line must match. Also writes
//!                       the table to DIR/cosim.csv.
//!
//! tb/run.sh does the whole thing.

use adsb::crc::ADSB;
use adsb::experiment::random_trial;
use adsb::message::accept;
use adsb::receiver::{Event, Receiver};
use adsb::signal::{FRAME_SAMPLES, Rng, noise, transmit};
use std::{fs, path::Path, process::ExitCode};

const TRIALS: usize = 500;

fn random_message(rng: &mut Rng) -> u128 {
    ADSB.append_parity(17 << 83 | (rng.next() as u128 & (1 << 56) - 1))
}

fn make(dir: &Path, level_trials: usize) {
    fs::create_dir_all(dir).unwrap();
    let save = |name: &str, samples: Vec<u8>| fs::write(dir.join(format!("{name}.samples")), samples).unwrap();

    // Random messages at random times, at every noise level.
    for db in 0..=16 {
        let mut rng = Rng(6_000 + db);
        let trials = (0..level_trials).flat_map(|_| random_trial(db as f64, &mut rng).samples);
        save(&format!("snr_{db:02}"), trials.collect());
    }

    // Nobody transmitting, for 1 second.
    save("noise_only", noise(8_000_000, &mut Rng(5_100)));

    // Messages with no pause between them.
    let mut rng = Rng(5_200);
    let no_pause = (0..TRIALS).flat_map(|_| {
        let msg = random_message(&mut rng);
        transmit(msg, 0.0, FRAME_SAMPLES, 12.0, &mut rng)
    });
    save("back_to_back", no_pause.collect());

    // A stronger message starting in the middle of a weaker one.
    let mut rng = Rng(5_300);
    let mut overlapping = Vec::new();
    for _ in 0..TRIALS {
        let (first, second) = (random_trial(9.0, &mut rng), random_trial(18.0, &mut rng));
        let shift = (rng.next() % 900) as usize;
        overlapping.extend(&first.samples[..shift]);
        overlapping.extend(first.samples[shift..].iter().zip(&second.samples).map(|(a, b)| a.max(b)));
        overlapping.extend(&second.samples[1152 - shift..]);
    }
    save("overlapping", overlapping);

    // Two aircraft at almost the same moment, 0 to 12 samples apart, the second a little
    // stronger. This tests exactly when "slightly better" stops being good enough. It was
    // added because a deliberate fault in that rule went unnoticed (tb/mutants.sh).
    let mut rng = Rng(5_500);
    let mut near = Vec::new();
    for i in 0..4 * TRIALS {
        let first = random_message(&mut rng);
        let second = random_message(&mut rng);
        let apart = (i % 13) as f64 + rng.uniform();
        let a = transmit(first, 64.0, 1152, 14.0, &mut rng);
        let b = transmit(second, 64.0 + apart, 1152, 15.5, &mut rng);
        near.extend(a.iter().zip(&b).map(|(a, b)| *a.max(b)));
    }
    save("near_collisions", near);

    // Not radio at all: inputs chosen to reach the largest sums and rare branches.
    let mut rng = Rng(5_400);
    save("random_bytes", (0..2_000_000).map(|_| rng.next() as u8).collect());
    save("only_0_and_255", (0..2_000_000).map(|_| if rng.next() & 1 == 0 { 0 } else { 255 }).collect());
    save("full_scale", (0..TRIALS).flat_map(|_| random_trial(40.0, &mut rng).samples).collect());
    let mut flat = vec![0u8; 5_000];
    flat.extend(vec![255u8; 5_000]);
    flat.extend(vec![0u8; 5_000]);
    save("flat", flat);
}

/// Write an event exactly as the testbench does.
fn line(event: Event) -> String {
    match event {
        Event::Preamble { at, score } => format!("P {at} {score}"),
        Event::Message { at, msg, remainder } => {
            format!("M {at} {msg:028x} {remainder:06x} {}", accept(msg, remainder) as u8)
        }
    }
}

/// Returns how many files disagree.
fn compare(dir: &Path) -> usize {
    let mut files: Vec<_> = fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "samples")).collect();
    files.sort();
    assert!(!files.is_empty(), "no sample files, run `cosim make` first");

    let (mut bad, mut all_samples, mut all_events) = (0, 0, 0);
    let mut csv = String::from("file,samples,preambles,messages,accepted,agrees\n");
    println!("{:<16} {:>9} {:>9} {:>8} {:>8}", "file", "samples", "preambles", "messages", "accepted");
    for path in &files {
        let samples = fs::read(path).unwrap();
        let expected = Receiver::new().push_all(&samples);
        let text = fs::read_to_string(path.with_extension("events")).unwrap_or_default();
        let hardware: Vec<&str> = text.lines().collect();

        let count = |keep: fn(&Event) -> bool| expected.iter().filter(|e| keep(e)).count();
        let name = path.file_stem().unwrap().to_string_lossy();
        let preambles = count(|e| matches!(e, Event::Preamble { .. }));
        let messages = count(|e| matches!(e, Event::Message { .. }));
        let accepted = count(|e| matches!(*e, Event::Message { msg, remainder, .. } if accept(msg, remainder)));
        print!("{name:<16} {:>9} {preambles:>9} {messages:>8} {accepted:>8}", samples.len());
        let bad_before = bad;

        let mismatch = expected.iter().zip(&hardware).position(|(e, h)| line(*e) != *h);
        if let Some(i) = mismatch {
            println!("  DIFFERENT at event {i}\n   Rust:     {}\n   hardware: {}", line(expected[i]), hardware[i]);
            bad += 1;
        } else if expected.len() != hardware.len() {
            println!("  DIFFERENT: Rust has {} events, hardware {}", expected.len(), hardware.len());
            bad += 1;
        } else {
            println!("  same");
        }
        let agrees = if bad == bad_before { "yes" } else { "NO" };
        csv += &format!("{name},{},{preambles},{messages},{accepted},{agrees}\n", samples.len());
        all_samples += samples.len();
        all_events += expected.len();
    }
    fs::write(dir.join("cosim.csv"), csv).unwrap();
    println!("{} files, {all_samples} samples, {all_events} events, {bad} files different", files.len());
    bad
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    match (args.get(1).map(String::as_str), args.get(2)) {
        (Some("make"), Some(dir)) => {
            let trials = args.get(3).map_or(TRIALS, |n| n.parse().expect("expected a whole number"));
            make(Path::new(dir), trials)
        }
        (Some("compare"), Some(dir)) => if compare(Path::new(dir)) > 0 { return ExitCode::FAILURE },
        _ => {
            eprintln!("usage: cosim make DIR [N], or cosim compare DIR");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
