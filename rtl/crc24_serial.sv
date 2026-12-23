// The long division from stage 1, one bit per step.
//
// The register is the "remainder so far". Each new bit shifts in from the right. If a 1
// falls off the left, XOR the generator in. The generator is 25 bits, 1FFF409. Its top 1
// always meets the 1 that fell off and cancels it, so only the lower 24 bits are needed.
//
// After all 112 bits the register is 0 for an undamaged message.
module crc24_serial (
    input  logic        clk,
    input  logic        rst,
    input  logic        bit_valid,
    input  logic        bit_value,
    input  logic        bit_first,   // begin a new message with this bit
    output logic [23:0] remainder
);
    localparam logic [23:0] GENERATOR = 24'hFFF409;

    logic [23:0] base;
    assign base = bit_first ? 24'd0 : remainder;

    always_ff @(posedge clk) begin
        if (rst)
            remainder <= '0;
        else if (bit_valid)
            remainder <= {base[22:0], bit_value} ^ (base[23] ? GENERATOR : 24'd0);
    end
endmodule
