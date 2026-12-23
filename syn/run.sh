#!/bin/bash
# Area and speed of the receiver on a small FPGA (Lattice ECP5-25F, speed grade 6),
# using the open-source tools Yosys and nextpnr. Three placement seeds, because one run
# can be lucky. Run from anywhere:   bash syn/run.sh [work folder]
set -euo pipefail
top=$(cd "$(dirname "$0")/.." && pwd)
work=${1:-$top/build}
mkdir -p "$work" && cd "$work"

yosys -q -l yosys.log -p "read_verilog -sv $(ls "$top"/rtl/*.sv | tr '\n' ' ');
    synth_ecp5 -top adsb_rx -json adsb_rx.json; tee -o area.txt stat"

# nextpnr works harder when the target is hard to reach, so ask for 100 MHz and report what
# it gets. Missing 100 MHz is not a problem: one sample per clock needs only 8 MHz.
# --out-of-context: no pins are assigned, since this is a block inside a larger chip.
for seed in 1 2 3; do
    nextpnr-ecp5 --25k --speed 6 --out-of-context --freq 100 --seed $seed --threads 1 \
        --json adsb_rx.json > pnr_$seed.log 2>&1 || { tail -5 pnr_$seed.log; exit 1; } &
done
wait

{
    echo "ECP5-25F, speed grade 6, $(yosys -V | cut -d' ' -f1,2), $(nextpnr-ecp5 --version 2>&1 | grep -o 'nextpnr-[0-9][^)]*')"
    grep -E 'CCU2C|LUT4|PFUMX|TRELLIS_FF' area.txt
    grep -E 'TRELLIS_COMB' pnr_1.log | grep '%' | tail -1 | sed 's/^Info: *//'
    for seed in 1 2 3; do
        echo "seed $seed: $(grep 'Max frequency' pnr_$seed.log | tail -1 | grep -o '[0-9.]* MHz' | head -1)"
    done
} | tee summary.txt
