// Looks for the 8 us preamble in a stream of 8-bit samples (4 samples per half-bit chip).
//
// The window holds the newest 64 samples. 16 of them should be pulses ("on").
// A preamble is reported when the average "on" sample is more than twice the average
// of the rest, which works out to 5 * on > 2 * total.
//
// Adding 64 numbers every clock would be slow and large, so both sums are running
// totals: add the sample that enters, subtract the one that leaves.
//
// hit, score, out_valid and out_sample all belong to the same sample, two clocks after
// it came in.
module preamble_detector (
    input  logic        clk,
    input  logic        rst,          // synchronous, active high
    input  logic        in_valid,
    input  logic [7:0]  in_sample,
    output logic        out_valid,
    output logic [7:0]  out_sample,
    output logic        hit,
    output logic [13:0] score         // 4 * on - total, only meaningful when hit is 1
);
    logic [7:0]  window [64];         // window[0] is the newest
    logic [11:0] on;                  // 16 samples x 255 =  4080
    logic [13:0] total;               // 64 samples x 255 = 16320
    logic        valid_1;

    // Pulses are in chips 0, 2, 7 and 9. Chip c covers window[60-4c] to window[63-4c].
    // Each clock, every one of those groups gains one sample and loses one.
    logic [9:0] entering, leaving;    // 4 samples x 255 = 1020
    always_comb begin
        entering = 10'(window[59]) + 10'(window[51]) + 10'(window[31]) + 10'(window[23]);
        leaving  = 10'(window[63]) + 10'(window[55]) + 10'(window[35]) + 10'(window[27]);
    end

    // Clock 1: shift the window and update the sums.
    always_ff @(posedge clk) begin
        if (rst) begin
            for (int i = 0; i < 64; i++) window[i] <= '0;
            on      <= '0;
            total   <= '0;
            valid_1 <= 1'b0;
        end else begin
            valid_1 <= in_valid;
            if (in_valid) begin
                window[0] <= in_sample;
                for (int i = 1; i < 64; i++) window[i] <= window[i-1];
                on    <= on + 12'(entering) - 12'(leaving);
                total <= total + 14'(in_sample) - 14'(window[63]);
            end
        end
    end

    // Clock 2: compare. x5 is x4 + x1, and x2 and x4 are just wires.
    // A hit means total < 2.5 * on, so 4 * on - total cannot be negative.
    always_ff @(posedge clk) begin
        if (rst) begin
            out_valid  <= 1'b0;
            out_sample <= '0;
            hit        <= 1'b0;
            score      <= '0;
        end else begin
            out_valid  <= valid_1;
            out_sample <= window[0];
            hit        <= valid_1 && (15'({on, 2'b00}) + 15'(on) > {total, 1'b0});
            score      <= {on, 2'b00} - total;
        end
    end
endmodule
