#!/bin/bash
# Compare the hardware with the Rust model, sample for sample.
# Needs verilator and cargo on the PATH. Uses 3 processes. Run from anywhere:
#   bash tb/run.sh [work folder] [messages per noise level]
set -euo pipefail
top=$(cd "$(dirname "$0")/.." && pwd)
work=${1:-$top/build}
rtl=${RTL:-$top/rtl}              # mutants.sh points this at a damaged copy
mkdir -p "$work"

verilator --lint-only -Wall --top-module adsb_rx "$rtl"/*.sv > "$work/lint.log" 2>&1 \
    || { cat "$work/lint.log"; exit 1; }
verilator --binary --timing -O3 -j 3 \
    --top-module adsb_rx_tb --Mdir "$work/verilated" \
    "$rtl"/*.sv "$top/tb/adsb_rx_tb.sv" > "$work/verilator.log" 2>&1 \
    || { tail -20 "$work/verilator.log"; exit 1; }

cd "$top/model"
cargo build --quiet --release --bin cosim
cosim=${CARGO_TARGET_DIR:-target}/release/cosim
[ -f "$work/flat.samples" ] || "$cosim" make "$work" "${2:-500}"

simulate() {                      # any extra arguments go to the testbench
    rm -f "$work"/*.events         # never compare with an old run
    ls "$work"/*.samples | sed 's/\.samples$//' | xargs -P 3 -I{} \
        "$work/verilated/Vadsb_rx_tb" +samples={}.samples +events={}.events "$@" > "$work/sim.log"
}

echo "== one sample every clock"
simulate
"$cosim" compare "$work"
echo "== random idle clocks between samples"
simulate +gaps
"$cosim" compare "$work"
