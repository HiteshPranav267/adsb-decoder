// ADS-B receiver: 8-bit magnitude samples at 8 MS/s in, 112-bit messages out.
//
//   samples -> preamble_detector -> bit_slicer -> crc24_serial
//                                             \-> message shift register
//
// This top level holds the rule for when a preamble may start or restart reception.
// It must match Receiver::push in model/src/receiver.rs exactly.
//
// Latency, in clocks after the sample that completes it: 3 for a preamble, 4 for a message.
// It takes one sample every clock, or fewer if in_valid is low some of the time.
module adsb_rx (
    input  logic         clk,
    input  logic         rst,             // synchronous, active high
    input  logic         in_valid,
    input  logic [7:0]   in_sample,
    output logic         preamble_valid,  // one clock: reception started or restarted
    output logic [13:0]  preamble_score,
    output logic         msg_valid,       // one clock: 112 bits are ready
    output logic [111:0] msg,
    output logic [23:0]  msg_remainder,   // 0 means the CRC passed
    output logic         msg_ok           // the CRC passed and the format is ADS-B
);
    logic        valid, hit, start, better;
    logic [7:0]  sample;
    logic [13:0] score, best;
    logic [5:0]  blind;                   // samples to wait before looking again
    logic        busy, settling, finishing;
    logic        bit_valid, bit_value, bit_first, bit_last;

    preamble_detector detector (
        .clk, .rst, .in_valid, .in_sample,
        .out_valid(valid), .out_sample(sample), .hit, .score
    );

    // In the first 4 samples any better score wins, to get the timing right. After that a
    // new preamble must score 1.5 times better, because data can look a little like one.
    always_comb begin
        if (!busy)         better = 1'b1;
        else if (settling) better = score > best;
        else               better = 16'({score, 1'b0}) > 16'({best, 1'b0}) + 16'(best);
        start = valid && hit && blind == '0 && better;
    end

    always_ff @(posedge clk) begin
        if (rst) begin
            best           <= '0;
            blind          <= '0;
            preamble_valid <= 1'b0;
            preamble_score <= '0;
        end else begin
            if (start) best <= score;
            // After a message, wait until its last bits have left the window.
            if (finishing)                  blind <= 6'd63;
            else if (valid && blind != '0)  blind <= blind - 6'd1;
            preamble_valid <= start;
            preamble_score <= score;
        end
    end

    bit_slicer slicer (
        .clk, .rst, .valid, .sample, .start, .busy, .settling, .finishing,
        .bit_valid, .bit_value, .bit_first, .bit_last
    );

    crc24_serial crc (
        .clk, .rst, .bit_valid, .bit_value, .bit_first, .remainder(msg_remainder)
    );

    always_ff @(posedge clk) begin
        if (rst) begin
            msg       <= '0;
            msg_valid <= 1'b0;
        end else begin
            if (bit_valid) msg <= {msg[110:0], bit_value};
            msg_valid <= bit_valid && bit_last;
        end
    end
    // The CRC also passes for all zeros and for a message read one bit early, so check the
    // downlink format too: 17 or 18.
    assign msg_ok = msg_remainder == '0 && (msg[111:107] == 5'd17 || msg[111:107] == 5'd18);
endmodule
