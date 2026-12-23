//! Stage 6: measure detection rate against signal-to-noise ratio.
//! Run from the model/ folder: cargo run --release --bin sweep
//! Optional arguments: trials per point, then seconds of empty noise per seed.
//! Writes results/detection.csv, results/noise.csv and docs/detection.svg.

use adsb::experiment::{Counts, run, run_noise, wilson};
use adsb::signal::SAMPLE_RATE;
use std::fs;

const FIRST_DB: i32 = 0;
const LAST_DB: i32 = 16;
const THREADS: usize = 3;

/// Run `jobs` jobs on a few threads and return the results in order.
fn in_parallel<T: Send>(jobs: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let mut results: Vec<(usize, T)> = std::thread::scope(|scope| {
        let work = &work;
        // Each thread takes every 3rd job. `move` copies `part` into the thread.
        let handles: Vec<_> = (0..THREADS)
            .map(|part| scope.spawn(move || {
                (part..jobs).step_by(THREADS).map(|job| (job, work(job))).collect::<Vec<_>>()
            }))
            .collect();
        handles.into_iter().flat_map(|handle| handle.join().unwrap()).collect()
    });
    results.sort_by_key(|(job, _)| *job);
    results.into_iter().map(|(_, result)| result).collect()
}

fn main() {
    let argument = |n: usize, default: u64| {
        std::env::args().nth(n).map_or(default, |text| text.parse().expect("expected a whole number"))
    };
    let trials = argument(1, 10_000) as u32;
    let noise_seconds = argument(2, 15);

    let seed = |db: i32| 6_000 + db as u64;
    let points: Vec<(i32, Counts)> = in_parallel((LAST_DB - FIRST_DB + 1) as usize, |i| {
        let db = FIRST_DB + i as i32;
        (db, run(db as f64, trials, seed(db)))
    });

    let mut csv = String::from("snr_db,seed,trials,preamble_found,received,wrong_accepted,saved_by_format,\
        preamble_low,preamble_high,received_low,received_high\n");
    println!("{:>6} {:>9} {:>9}  (percent of {trials} trials)", "SNR dB", "preamble", "received");
    for (db, c) in &points {
        let (pl, ph) = wilson(c.preamble_found, c.trials);
        let (rl, rh) = wilson(c.received, c.trials);
        csv += &format!("{db},{},{},{},{},{},{},{pl:.5},{ph:.5},{rl:.5},{rh:.5}\n",
            seed(*db), c.trials, c.preamble_found, c.received, c.wrong_accepted, c.saved_by_format);
        let percent = |hits: u32| 100.0 * hits as f64 / c.trials as f64;
        println!("{db:>6} {:>9.2} {:>9.2}", percent(c.preamble_found), percent(c.received));
    }

    let noise = in_parallel(4, |i| (7_000 + i as u64, run_noise(noise_seconds * SAMPLE_RATE as u64, 7_000 + i as u64)));
    let mut noise_csv = String::from("seed,seconds,false_preambles,false_messages,crc_passes\n");
    for (seed, (preambles, messages, passes)) in noise {
        noise_csv += &format!("{seed},{noise_seconds},{preambles},{messages},{passes}\n");
    }
    println!("\nEmpty noise:\n{noise_csv}");

    fs::create_dir_all("../results").unwrap();
    fs::write("../results/detection.csv", csv).unwrap();
    fs::write("../results/noise.csv", noise_csv).unwrap();
    fs::write("../docs/detection.svg", chart(&points)).unwrap();
}

/// Draw the chart as SVG, which is just text describing shapes.
fn chart(points: &[(i32, Counts)]) -> String {
    let x = |db: f64| 70.0 + (db - FIRST_DB as f64) * 640.0 / (LAST_DB - FIRST_DB) as f64;
    let y = |rate: f64| 350.0 - 300.0 * rate;
    let mut svg = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 760 420\" \
        font-family=\"Segoe UI, Arial, sans-serif\" font-size=\"14\" fill=\"#15211c\">\n\
        <rect width=\"760\" height=\"420\" fill=\"#fbfcf7\"/>\n");
    for i in 0..=5 {
        let (rate, at) = (i as f64 / 5.0, y(i as f64 / 5.0));
        svg += &format!("<path d=\"M70 {at}H710\" stroke=\"#c4cdc7\"/><text x=\"60\" y=\"{}\" \
            text-anchor=\"end\">{:.0}%</text>\n", at + 5.0, rate * 100.0);
    }
    for db in (FIRST_DB..=LAST_DB).step_by(2) {
        svg += &format!("<text x=\"{}\" y=\"372\" text-anchor=\"middle\">{db}</text>\n", x(db as f64));
    }
    svg += &format!("<text x=\"390\" y=\"402\" text-anchor=\"middle\">Signal-to-noise ratio while a \
        pulse is on, in 8 MHz (dB)</text>\n<text x=\"70\" y=\"28\">Messages found and received, \
        {} random messages per point</text>\n\
        <text x=\"710\" y=\"338\" text-anchor=\"end\" fill=\"#45544c\">95% intervals: bars behind the dots</text>\n", points[0].1.trials);

    // Two curves: a function that picks the count, a colour, and a label with its position.
    let curves: [(fn(&Counts) -> u32, &str, &str, f64, f64, &str); 2] = [
        (|c| c.preamble_found, "#0b57a4", "preamble found", 3.6, 0.60, "end"),
        (|c| c.received, "#b3261e", "whole message received, CRC passed", 6.9, 0.50, "start"),
    ];
    for (count, colour, label, label_db, label_rate, anchor) in curves {
        let mut line = String::new();
        for (i, (db, c)) in points.iter().enumerate() {
            let (px, rate) = (x(*db as f64), count(c) as f64 / c.trials as f64);
            let (low, high) = wilson(count(c), c.trials);
            line += &format!("{}{px:.1} {:.1}", if i == 0 { "M" } else { "L" }, y(rate));
            svg += &format!("<path d=\"M{px:.1} {:.1}V{:.1}\" stroke=\"{colour}\" stroke-width=\"5\" \
                opacity=\"0.4\"/><circle cx=\"{px:.1}\" cy=\"{:.1}\" r=\"3\" fill=\"{colour}\"/>\n", y(low), y(high), y(rate));
        }
        svg += &format!("<path d=\"{line}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"2\"/>\
            <text x=\"{:.1}\" y=\"{:.1}\" fill=\"{colour}\" text-anchor=\"{anchor}\">{label}</text>\n", x(label_db), y(label_rate));
    }
    svg + "</svg>\n"
}
