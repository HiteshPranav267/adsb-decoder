// Feeds a file of samples to the receiver and writes down everything it reports.
// The Rust model reads the same file, and `cosim compare` checks that both say the same.
//
//   +samples=FILE   one byte per sample
//   +events=FILE    output, one line per event
//   +gaps           leave random idle clocks between samples
module adsb_rx_tb;
    logic         clk = 0, rst = 1, in_valid = 0;
    logic [7:0]   in_sample = 0;
    logic         preamble_valid, msg_valid, msg_ok;
    logic [13:0]  preamble_score;
    logic [111:0] msg;
    logic [23:0]  msg_remainder;

    adsb_rx dut (.*);

    always #5 clk = ~clk;

    // Remember which sample went in on each of the last few clocks. Events are matched to
    // samples through the documented latency, so a wrong latency also shows up as an error.
    longint number = 0;
    longint history [5];

    string samples_name, events_name;
    int    samples_file, events_file, value;
    bit    gaps;
    logic [15:0] lfsr = 16'hACE1;   // a small shift-register random source for the gaps

    initial begin
        if (!$value$plusargs("samples=%s", samples_name)) $fatal(1, "need +samples=FILE");
        if (!$value$plusargs("events=%s", events_name))   $fatal(1, "need +events=FILE");
        gaps = $test$plusargs("gaps") != 0;
        samples_file = $fopen(samples_name, "rb");
        events_file  = $fopen(events_name, "w");
        if (samples_file == 0 || events_file == 0) $fatal(1, "cannot open the files");

        repeat (3) @(negedge clk);
        rst   = 0;
        value = $fgetc(samples_file);
        while (value != -1) begin
            lfsr = {lfsr[14:0], lfsr[15] ^ lfsr[13] ^ lfsr[12] ^ lfsr[10]};
            if (gaps && lfsr[1:0] == 2'b00) begin
                in_valid  = 0;
                in_sample = lfsr[15:8];     // junk that must be ignored
            end else begin
                in_valid  = 1;
                in_sample = value[7:0];
                value     = $fgetc(samples_file);
            end
            @(negedge clk);
        end
        in_valid = 0;
        repeat (8) @(negedge clk);          // let the last results come out
        $fclose(events_file);
        $finish;
    end

    // Inputs change on the falling edge, so everything is steady at the rising edge.
    always @(posedge clk) if (!rst) begin
        if (msg_valid)
            $fdisplay(events_file, "M %0d %028x %06x %0d", history[3], msg, msg_remainder, msg_ok);
        if (preamble_valid) $fdisplay(events_file, "P %0d %0d", history[2], preamble_score);
        for (int i = 4; i > 0; i--) history[i] <= history[i-1];
        history[0] <= number;
        if (in_valid) number <= number + 1;
    end
endmodule
