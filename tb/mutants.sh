#!/bin/bash
# Is the comparison able to fail? Damage the hardware in one place at a time and check
# that run.sh notices. A mutant that survives means the tests have a hole.
set -uo pipefail
top=$(cd "$(dirname "$0")/.." && pwd)
work=${1:-$top/build}
survivors=0

try() {   # description, file, text to replace, replacement
    local copy=$work/mutant
    rm -rf "$copy" && cp -r "$top/rtl" "$copy"
    sed -i "s/$3/$4/" "$copy/$2"
    if cmp -s "$copy/$2" "$top/rtl/$2"; then echo "NOT APPLIED  $1"; survivors=$((survivors+1)); return; fi
    if RTL=$copy bash "$top/tb/run.sh" "$work" > "$work/mutant.log" 2>&1; then
        echo "SURVIVED     $1"; survivors=$((survivors+1))
    elif grep -q DIFFERENT "$work/mutant.log"; then
        echo "caught       $1  ($(grep -c DIFFERENT "$work/mutant.log") files differ)"
    else
        echo "DID NOT RUN  $1"; tail -5 "$work/mutant.log"; survivors=$((survivors+1))
    fi
}

try "one preamble tap off by one"        preamble_detector.sv "window\[31\])" "window[30])"
try "threshold > becomes >="             preamble_detector.sv "15'(on) >" "15'(on) >="
try "running total one bit too narrow"   preamble_detector.sv "total <= total + 14'(in_sample) - 14'(window\[63\])" "total <= 14'(13'(total + 14'(in_sample) - 14'(window[63])))"
try "a tie between halves reads as 1"    bit_slicer.sv "next_balance > 0" "next_balance >= 0"
try "settling lasts 5 samples, not 4"    bit_slicer.sv "count < 10'd4" "count < 10'd5"
try "one generator bit wrong"            crc24_serial.sv "FFF409" "FFF408"
try "blind for 62 samples, not 63"       adsb_rx.sv "6'd63" "6'd62"
try "restart needs 1.5x or equal"        adsb_rx.sv "16'({score, 1'b0}) >" "16'({score, 1'b0}) >="
try "format check looks for 16, not 17"  adsb_rx.sv "5'd17" "5'd16"
try "blind counter ignores in_valid"     adsb_rx.sv "else if (valid \&\& blind" "else if (blind"

echo "$survivors not caught"
exit $((survivors > 0))
