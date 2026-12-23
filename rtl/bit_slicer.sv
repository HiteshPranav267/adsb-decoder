// Turns samples into bits. A bit is 8 samples: if the first 4 add up to more than the
// last 4 it is a 1, otherwise a 0.
//
// `start` comes with the last sample of the preamble. The next valid sample is the first
// of bit 1. A start during a message drops that message and begins again.
module bit_slicer (
    input  logic       clk,
    input  logic       rst,
    input  logic       valid,
    input  logic [7:0] sample,
    input  logic       start,
    output logic       busy,       // a message is being received
    output logic       settling,   // fewer than 4 samples taken since the start
    output logic       finishing,  // this sample is the last one of the message
    output logic       bit_valid,
    output logic       bit_value,
    output logic       bit_first,
    output logic       bit_last
);
    logic [9:0] count;             // samples taken: bit number in [9:3], position in [2:0]

    // Add the first half and subtract the second, so the sign gives the answer.
    // 4 x 255 = 1020 needs 11 bits with a sign.
    logic signed [10:0] balance, base, next_balance;
    logic signed [10:0] amount;
    logic               take;

    always_comb begin
        take         = valid && busy && !start;
        settling     = count < 10'd4;
        finishing    = take && count == 10'd895;  // 112 x 8 - 1
        amount       = signed'({3'b000, sample});
        base         = count[2:0] == 3'd0 ? 11'sd0 : balance;
        next_balance = count[2] ? base - amount : base + amount;
    end

    always_ff @(posedge clk) begin
        if (rst) begin
            busy      <= 1'b0;
            count     <= '0;
            balance   <= '0;
            bit_valid <= 1'b0;
            bit_value <= 1'b0;
            bit_first <= 1'b0;
            bit_last  <= 1'b0;
        end else begin
            bit_valid <= take && count[2:0] == 3'd7;
            bit_value <= next_balance > 0;
            bit_first <= count[9:3] == 7'd0;
            bit_last  <= count[9:3] == 7'd111;
            if (start) begin
                busy  <= 1'b1;
                count <= '0;
            end else if (take) begin
                balance <= next_balance;
                count   <= count + 10'd1;
                if (finishing) busy <= 1'b0;
            end
        end
    end
endmodule
