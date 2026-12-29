// Build:  typst compile --root . --font-path docs/manual/fonts --ignore-system-fonts docs/manual/manual.typ docs/ADSB_Decoder_Manual.pdf
#import "style.typ": *
#show: book

// ---------------------------------------------------------------- cover
#set page(width: 128mm, height: 235mm, margin: 0mm)
#image("front.svg", width: 128mm, height: 235mm)

#set page(margin: (inside: 14mm, outside: 14mm, top: 15mm, bottom: 21mm), footer: footer, footer-descent: 6mm, numbering: "1")

// ---------------------------------------------------------------- imprint and contents
#page(footer: none)[
  #v(1fr)
  #head("Say again? The ADS-B decoder", size: 15pt, weight: 900)

  On the radio, “say again” means: please repeat, I did not get that. An aircraft that broadcasts ADS-B cannot be
  asked to repeat anything. The receiver gets one try at each message. This book is about making that try count.

  #data-table(columns: (30mm, 1fr),
    th[Written by], [Hitesh Pranav Reddy],
    [*Edition*], [First, December 2026],
    [*Play with it*], [#link("https://hiteshpranav267.github.io/adsb-decoder/")[hiteshpranav267.github.io/adsb-decoder]],
    [*Code and notes*], [#link("https://github.com/HiteshPranav267/adsb-decoder")[github.com/HiteshPranav267/adsb-decoder]],
    [*Sources*], [Formats, generator and published messages: Junzi Sun, #link("https://mode-s.org/1090mhz/")[_The 1090 Megahertz Riddle_]])

  #stub("For learning only")[Not for navigation. Every signal in this project is simulated, and it only receives. It never transmits.]

  #text(size: 8.4pt, fill: soft)[The ones and zeros on the cover are a real message in the right order, apart from the ones hit by lightning.
  Each chapter opens with a boarding pass. The bars on it are the gate number, sent the way an aircraft would send it:
  eight bits, one pulse each, early for 1 and late for 0.]
]
#counter(page).update(1)

#page(fill: night, footer: none)[
  #place(hide(heading(level: 1, numbering: none, outlined: false, bookmarked: true)[Contents])) <contents>
  #text(font: "Yellowtail", size: 34pt, fill: sun)[Departures]
  #v(3mm)
  #set par(justify: false)
  #context {
    let gates = query(heading.where(level: 1, outlined: true))
    grid(columns: (13mm, 1fr, 12mm), row-gutter: 5mm,
      head("Gate", size: 8.5pt, fill: rule, weight: 400), head("Destination", size: 8.5pt, fill: rule, weight: 400), align(right, head("Page", size: 8.5pt, fill: rule, weight: 400)),
      ..gates.map(gate => {
        let n = counter(heading).at(gate.location()).first()
        let parts = query(selector(heading.where(level: 2)).after(gate.location()))
          .filter(it => counter(heading).at(it.location()).first() == n)
        let go = body => link(gate.location(), body)
        (go(typed(str(n), size: 15pt, fill: sun)),
         { go(typed(upper(gate.body), size: 12.5pt, fill: white)); linebreak()
           text(font: "Jost", size: 8.4pt, fill: rgb("#a9c3c8"), parts.map(it => link(it.location(), it.body)).join([ · ])) },
         align(right, go(typed(str(counter(page).at(gate.location()).first()), size: 15pt, fill: sun))))
      }).flatten())
  }
  #v(1fr)
  #block(fill: teal, radius: 1mm, inset: 9pt, width: 100%, {
    head("Short of time?", size: 11pt, fill: sun); linebreak()
    text(font: "Jost", size: 9pt, fill: white)[Two minutes: open the live page and lose a plane. Five minutes: read #link(<rust>)[gate 5]. You only forgot a command: #link(<quick>)[gate 9].]
  })
]

// ---------------------------------------------------------------- 1
#chapter("What is this?", "I have never heard of ADS-B", "I know what the project does")

Every airliner keeps announcing itself by radio: who it is, how high it is, how fast it is going. The announcements
are called *ADS-B*, they go out on 1090 MHz, and they are not secret. Anyone with an aerial may listen. That is where the
little planes on flight-tracking websites come from.

Listening is the easy part. Each message is a burst of 112 bits that lasts 120 microseconds with its opening pulses,
it arrives without warning, and a distant aircraft is hardly stronger than the background noise.

This project is a receiver for those messages. It has to do three things:

+ *Notice* that a message has started.
+ *Read* its 112 bits, although noise is mixed into every one.
+ *Decide* whether to trust the result, or throw it away.

== Two receivers, one job

The receiver exists twice. One is a program in *Rust*. The other is a *digital circuit*, written in SystemVerilog, the
sort of description that chips and FPGAs are made from. They work differently inside and must give the same answer for
every signal.

#block(width: 100%, above: 10pt, below: 10pt, {
  set par(justify: false); set text(hyphenate: false)
  let card(body, fill) = block(fill: fill, radius: 1mm, inset: 6pt, width: 100%, align(center, body))
  let w(body) = head(body, size: 9pt, fill: white)
  grid(columns: (1fr, 6mm, 1.25fr, 6mm, 1fr), align: horizon, 
    card(w[A message, buried in noise], brick), align(center, head[→]),
    stack(spacing: 2mm, card(w[Rust receiver], teal), card(w[Circuit in SystemVerilog], teal)),
    align(center, head[→]), card(w[The same answer?], wine))
})

The Rust side also makes the noisy signals, and it runs the web page you can play with. That is the part to try first.

#pagebreak()
== Who would want this?

- *Someone learning chip design.* It is a complete small receiver: an idea, a model, a circuit, a comparison and a
  measured result, each small enough to read in one sitting.
- *Someone curious about radio.* You can see exactly how a message drowns, one bit at a time.
- *Someone judging my work.* Every claim says how it was checked, and the checks can be repeated.

== What makes it worth a look

- *The page runs the tested code.* Every message, bit and check on it comes from the same Rust files that the tests check. JavaScript
  only moves the planes and draws. #link(<rust>)[Gate 5] shows how.
- *Two versions, written differently on purpose.* The Rust receiver adds up a whole window every time. The circuit keeps a
  running total. When two such different methods agree on 212 million samples, a shared slip is less likely.
- *The checks were checked.* I broke the circuit in ten ways to see whether the comparison would notice. It missed one at
  first, and #link(<circuit>)[gate 6] says which and why.
- *The weak side is measured too.* There is a chart of how many messages are lost, not only a message that works.

== How to read this book

Start with the live page and come back when something surprises you. Gates 1 to 3 need no programming. Gate 4 is for people who
want to run everything. Gates 5 and 6 are for people who write C++ or SystemVerilog and wonder what the code looks like.

#stub("What it is not")[It is not a flight tracker. No radio is connected, the circuit has not run on a real board, and
aircraft positions are not decoded. #link(<limits>)[Gate 8] has the full list.]

// ---------------------------------------------------------------- 2
#chapter("How it works", "I know what a bit is", "I could explain it to a friend")

== A message is one long number

A message has 112 bits. Here is a published one, written as 28 hex digits of 4 bits each:

#align(center, block(above: 9pt, below: 9pt, {
  let part(digits, name, colour) = box(fill: colour, inset: (x: 4pt, y: 5pt), align(center, stack(spacing: 4pt, typed(digits, size: 9.4pt), text(font: "Jost", size: 7.6pt, name))))
  part("8D", "format", rgb("#bfe0e6")); part("4840D6", "address", rgb("#ffc4b3")); part("202CC371C32CE0", "contents", rgb("#cbe7a9")); part("576098", "check", rgb("#f3c0d9"))
}))

- *Format* says what kind of message it is. `8D` starts with the bits 10001, which is 17: ADS-B.
- *Address* is the aircraft's own number.
- *Contents* carry one thing at a time: a callsign, or a height, or a speed.
- *Check* is worked out from all the rest. It is how the receiver can tell that something was damaged.

The contents of this one are a callsign, six bits for each letter. A is 1, B is 2, and digits use their ASCII codes:

#data-table(columns: (1fr,) * 8, align: center,
  ..("001011", "001100", "001101", "110001", "110000", "110010", "110011", "100000").map(b => text(font: "Inconsolatazi4", size: 7.6pt, b)),
  ..("11", "12", "13", "49", "48", "50", "51", "32").map(n => [#n]),
  ..("K", "L", "M", "1", "0", "2", "3", "space").map(c => typed(c, size: if c == "space" { 7.4pt } else { 11pt })))

== Bits become pulses

Each bit lasts one microsecond and always has exactly one pulse in it. An early pulse means 1, a late pulse means 0.
So the receiver never has to ask “is this strong enough?”. It only asks which half was stronger.

#let trace(bits, height: 9mm, unit: 5.6mm) = {
  // draw a line that is high while there is a pulse
  let half = unit / 2
  let points = ((0mm, height),)
  let chips = bits.map(b => if b == 1 { (1, 0) } else if b == 0 { (0, 1) } else { b }).flatten()
  for (i, chip) in chips.enumerate() {
    let y = if chip == 1 { 0mm } else { height }
    points.push((i * half, y)); points.push(((i + 1) * half, y))
  }
  points.push((chips.len() * half, height))
  box(width: chips.len() * half, height: height, place(polygon(fill: coral.lighten(55%), stroke: 1.1pt + brick, ..points)))
}
#align(center, block(above: 10pt, below: 11pt, breakable: false, {
  trace(((1, 0), (1, 0), (0, 0), (0, 1), (0, 1), (0, 0), (0, 0), (0, 0), 1, 0, 1, 1), unit: 8mm)
  v(-2mm)
  grid(columns: (64mm, 8mm, 8mm, 8mm, 8mm), align: center, head("preamble: always the same", size: 8.6pt, weight: 400), ..("1", "0", "1", "1").map(b => typed(b, size: 11pt)))
}))

In front of every message come four pulses with a fixed rhythm, the *preamble*. Its gaps are longer than any gap the
bits can produce, so it says clearly: a message starts here.

== Finding the start

The receiver measures the signal 8 million times a second, 8 *samples* for each bit. It slides a window of 64 samples along and compares
the 16 places where the preamble should have pulses with the 48 places where it should not. If the first group is more
than twice as strong on average, it believes a message has begun.

That is a comparison and not a fixed limit, so it works for loud and faint aircraft alike.

== The check, small enough for paper

The check is called a *CRC*. It is a long division where every subtraction is an *XOR*: the result is 1 where two bits
differ and 0 where they match. Nothing is ever carried or borrowed, which is why it is so cheap in a circuit.

Let us send the four bits `1001`, with `1011` as the fixed number to divide by. That number has four bits, so the check
has three. The sender first puts three zeros on the end and divides:

#grid(columns: (1fr, 1fr), column-gutter: 6mm,
  block(fill: mist, radius: 1mm, inset: 8pt, width: 100%, breakable: false)[
    #head("The sender", size: 9.5pt, fill: teal)
    #set par(leading: 4pt, justify: false)
    #show raw: set text(font: "Courier Prime", size: 9.6pt)
    ```
    1001000
    1011
    -------
    0010000
      1011
    -------
    0000110
    ```
    Left over: *110*. It sends `1001` and then `110`.],
  block(fill: mist, radius: 1mm, inset: 8pt, width: 100%, breakable: false)[
    #head("The receiver", size: 9.5pt, fill: teal)
    #set par(leading: 4pt, justify: false)
    #show raw: set text(font: "Courier Prime", size: 9.6pt)
    ```
    1001110
    1011
    -------
    0010110
      1011
    -------
    0000000
    ```
    Left over: *000*. Nothing was damaged.])

The rule is: look at the next bit from the left. If it is 1, XOR the fixed number underneath it. If it is 0, move on.

Why does the receiver get zero? The sender put its remainder where the zeros had been, and anything XORed with itself
is 0. Flip any bit on the way and something is left over.

The real check works the same way with 88 data bits, a 25-bit divisor (`1FFF409` in hex) and a 24-bit remainder. You can
step through both versions on the page, under “The check”.

#stub("Not magic")[Damage that happens to have the same shape as the divisor leaves no trace. So a pass means “no error
detected” and not “certainly correct”. The page has a button that does this on purpose.]

// ---------------------------------------------------------------- 3
#chapter("Using the page", "I have a browser", "I can lose a plane and find it")

Open #link("https://hiteshpranav267.github.io/adsb-decoder/")[hiteshpranav267.github.io/adsb-decoder]. There is nothing to
install, and it works on a phone. Once it has loaded it needs no connection, because the receiver itself runs inside the page.

You are the tower. Drag a plane around and see when you stop hearing it. That is the whole idea. The other tabs show what
happened inside the receiver.

== Six missions

The strip at the top suggests what to try. Each mission notices by itself when you have done it, and then tells you why it
worked. You can skip them or hide them.

#data-table(columns: (7mm, 40mm, 1fr),
  [], th[Mission], th[What you find out],
  typed("1"), [*Lose a plane*], [Distance weakens the signal, but not the noise],
  typed("2"), [*Bring it back, at a new height*], [The height is in the message, not in the picture],
  typed("3"), [*Send your own name*], [Letters become bits, pulses, and letters again],
  typed("4"), [*Break one bit*], [One wrong bit out of 112 is always noticed],
  typed("5"), [*Fool the check*], [Some damage is not],
  typed("6"), [*Find the edge*], [How weak a signal can be before messages are lost])

Words with a dotted line under them can be tapped for an explanation.

== The sky

#shot("sky", [The first tab. Every aircraft on it is invented.],
  [*The mission.* What to try next. When it is done, the strip turns yellow and says why it worked.],
  [*The aerial.* The further right a plane is, the fainter its signal. The posts on the ground show the distance.],
  [*A plane.* Drag it with a finger or the mouse, or select it and use the arrow keys. Left and right is distance, up and down is height.],
  [*Its label* shows only what the tower has decoded. If it says “lost”, the last messages did not get through.],
  [*Eight real bits* on their way. Dark ones will be read correctly. Red ones arrive damaged and are thrown away. If they fade half way, the tower heard nothing.],
  [*Radio noise.* Turn it up and even near aircraft go silent.],
  [*Hold the planes still* if you want to take your time.])

#stub("How honest is it?")[The radio link and the receiver are the real Rust model. Only the step from distance to signal strength is
a simple picture: twice as far means a quarter of the power, and 100 km was set to 10 dB so that the edge is on the screen.]

#shot("pass", [Under the sky: the plane you touched last.],
  [*What the tower knows.* Grey values are old ones from a plane that is lost.],
  [*What happened to the last message*, in words.],
  [*Take it apart.* This opens the same message, with the same noise, on the next tab.],
  [*Your own callsign.* Up to 8 letters, digits or spaces. It is packed into bits, sent, and read back.],
  [*Exact distance and height*, for when dragging is too rough.])

=== Things to try

- Hold the planes still and move one slowly past the 150 km post. There is no sharp border. Some messages get through and some
  do not.
- Put a plane at 70 km and turn up the noise. It drops out just as if it had flown away. To the receiver, only the
  difference between signal and noise counts.
- Open “Everything sent so far” and read what the damaged messages would have said. Most look perfectly believable.

== One message

#shot("message", [All 112 bits of one message. Here one bit has been flipped by hand.], width: 82%,
  [*The verdict* follows every change you make.],
  [*A damaged bit.* Tap any bit to flip it. The colours match the parts below.],
  [*The damage nobody notices.* It flips 16 bits in the pattern of the divisor, and the check still passes.],
  [*What the bits say.* One wrong bit turned KLM1023 into another believable callsign. This is why the check matters.],
  [*The parts of the message*, with their values.])

== The signal

#shot("signal", [A message at 6 dB, where noise starts to win. One bit went wrong here.], width: 88%,
  [*Signal strength.* Moving the slider keeps the same noise and changes only the signal, so you can watch one bit tip over.],
  [*The preamble*: four pulses.],
  [*A wrong bit.* The noise in the wrong half was stronger than the pulse.],
  [*The moment of detection.* The coral line climbs above the grey one, and reception begins.],
  [*Pick a moment* to look at, here or by tapping the picture.],
  [*The registers* of the circuit at that moment.])

== The check

#shot("check", [The paper example from gate 2, after the first step.],
  [*Start with the 7-bit warm-up.* Then switch to the real message.],
  [*Step* does one line of the division. *Play* runs through all of it.],
  [*The leading bit.* It is 1, so the divisor goes under it.],
  [*The divisor*, called the generator.],
  [*The remainder so far.* A yellow bit was changed by the XOR.],
  [*The result.* Only the value after the last step counts.])

#stub("Try this")[Open “Damage the message first”, flip one bit and play the division again. Then undo it and choose “Damage it in a way the
CRC misses”. The division ends in 0, although several bits are wrong.]

== How far?

#shot("range", [A guess of 60, and what really happened.], width: 86%,
  [*Choose a strength.*],
  [*Make a guess first.* It is more fun, and you remember it better.],
  [*Send 100 random messages* through the real receiver.],
  [*How many arrived.*],
  [*Your runs are the open circles.* The lines are the recorded results, 10,000 messages for each point.])

== Is it right?

#shot("faults", [Ten faults were planted in the circuit, to see whether the tests notice.], width: 80%,
  [*Tap a fault*, for example a timing rule that lasts one sample too long.],
  [*What it does, and how many of the 25 signal files exposed it.* This one was caught by a single file, which was added because the first set of tests had missed the fault.])

// ---------------------------------------------------------------- 4
#chapter("Run it yourself", "I have a computer", "I have run every check")

You need this gate only if you want to change something or repeat the checks. For playing, the live page is enough.

== The page and the Rust tests

This works on Windows, Linux and macOS. It takes three steps.

+ Install Rust from #link("https://rustup.rs")[rustup.rs]. Then add the part that builds for browsers:
  #cmd[```
rustup target add wasm32-unknown-unknown
```]
+ Get the project and run its tests:
  #cmd[```
git clone https://github.com/HiteshPranav267/adsb-decoder
cd adsb-decoder/model
cargo test
```]
  All 45 tests should say `ok`.
+ Build the page, then open `ui/index.html` with a double-click:
  #cmd[```
cargo run --bin build_ui
```]

== Decode a message in the terminal

#cmd[```
cargo run --bin decode -- 8D4840D6202CC371C32CE0576098
```]
#out[```
DF (downlink format)       bits  1-5    17 (hex 11)
CA (capability)            bits  6-8    5 (hex 5)
ICAO address               bits  9-32   4735190 (hex 4840D6)
ME (message)               bits 33-88   9056417193602272 (hex 202CC371C32CE0)
PI (parity)                bits 89-112  5726360 (hex 576098)
TC (type code, inside ME)  bits 33-37   4 (hex 4)
CRC remainder 000000: pass

Callsign KLM1023
```]
After that it lists every field with its working. Change one digit and run it again: the check fails, and the program
refuses to say what the message means.

== The hardware checks

These need Linux, or Windows with WSL, and three free tools: Verilator, Yosys and nextpnr. The
#link("https://github.com/YosysHQ/oss-cad-suite-build")[OSS CAD Suite] has all of them in one download. Run them from the project folder.

#data-table(columns: (auto, 1fr),
  th[Command], th[What it does],
  raw("bash tb/run.sh"), [Sends about 26 million samples through the simulated circuit and through Rust, twice, and compares every event],
  raw("bash tb/run.sh build/full 10000"), [The same with every message behind the chart in gate 7],
  raw("bash tb/mutants.sh"), [Plants ten faults, one at a time, and expects each to be caught],
  raw("bash syn/run.sh"), [Fits the circuit to a small FPGA and reports size and speed])

The first command ends like this. The run below is from 29 December 2026, on my laptop.

#out[```
snr_15              576000      1503      500      500  same
snr_16              576000      1564      500      500  same
25 files, 25983326 samples, 33827 events, 0 files different
```]

To measure the chart again, run `cargo run --release --bin sweep` in the `model` folder.

// ---------------------------------------------------------------- 5
#chapter("The Rust part", "Why not just write C++?", "I see what Rust did here")
#metadata("rust") <rust>

The Rust program is called the *model*. It is the version of the receiver that is easy to read, and the circuit is
measured against it. If the model is wrong, everything is wrong, so it has to be hard to get wrong by accident.

== One model, four jobs

#data-table(columns: (28mm, 1fr),
  th[Job], th[How the model does it],
  [*Explain*], [It is the plain version of every step, with the hand-worked examples of this book as tests],
  [*Judge the circuit*], [It writes the test signals and then gives its own answer to each. The circuit must match line by line],
  [*Measure*], [It sent 170,000 random messages for the chart, on several threads],
  [*Run the page*], [The same files are compiled to WebAssembly, so the browser runs the tested code])

The last one is the part I like best. There is no second decoder in JavaScript that could drift away from the first. The page
only draws. When you drag a plane, the function that decides whether you still hear it is the one the circuit was
compared with.

#stub("To be fair")[C++ can be compiled for the browser too, and it can be just as fast. What Rust gave this project is not
speed. It is that several kinds of mistake are refused by the compiler or stop a test at once.]

== The long division, line by line

This is the whole check. The 112 bits fit in one `u128`, a 128-bit whole number that Rust has built in. Standard C++ has
no such type, only a compiler extension.

#excerpt("model/src/crc.rs", "pub fn divide(", 10)
#by-line(("1", [`&self` is like a `const` method in C++: it may read the object but not change it.]),
  ("2", [Variables are read-only unless marked `mut`. In C++ it is the other way round, and you must remember to write `const`.]),
  ("3", [`1..=n` counts from 1 up to and including n. No `<` or `<=` to mix up.]),
  ("5", [Is the leading bit a 1? This is the rule from gate 2.]),
  ("6", [XOR the divisor underneath it.]),
  ("9", [No semicolon, so this value is what the function returns.]))

If a shift goes past the end of a number, a test build of Rust stops and names the line. In C++ the same mistake is undefined
behaviour: it may appear to work today and fail with another compiler.

== “No value” is not zero

In an ADS-B speed field, 0 does not mean “standing still”. It means “not available”, and every real speed is sent one
higher. It is an easy thing to forget. In Rust the type remembers it:

#excerpt("model/src/payload.rs", "fn offset_by_one(", 3)
#by-line(("1", [`Option<i32>` means: either a number or nothing. It is like `std::optional<int>`.]),
  ("2", [0 becomes `None`. Anything else becomes `Some(value - 1)`.]))

A caller cannot use the number by accident, because an `Option` is not a number. It has to say what should happen when there
is `None`, or the program does not compile. A C++ `optional` can be opened without looking.

== Trust needs two reasons

A message counts only if the check leaves 0 *and* its format says ADS-B:

#excerpt("model/src/message.rs", "pub fn accept(", 3)

The second half was added after a surprise. In 170,000 simulated messages, three wrong ones passed the check. Each had been
read exactly one bit early. Dropping a final 0 from a multiple of the divisor gives another multiple, just as 420 and 42 are both
multiples of 7. The shifted format field gives it away.

== Tests next to the code

Rust keeps small tests in the same file as the code they test, and `cargo test` finds and runs them. There is no test
library to choose and no build file to write. This one damages every bit of a known message in turn:

#excerpt("model/src/crc.rs", "fn every_single_bit_flip_is_caught()", 5)
#by-line(("2", [All 112 positions.]), ("3", [Flip one bit, divide, and insist that something is left over. If not, the test fails and says which bit was missed.]))

A second test does the same for all 6,216 pairs of bits.

== The door to the browser

#excerpt("model/src/wasm.rs", "pub extern \"C\" fn ui_flip(", 4)
#by-line(("1", [`extern "C"` means the same as in C++: a plain function that other languages can call. JavaScript finds it by name.]),
  ("2", [The page's data sits inside a `Mutex`. The only way to reach it is to lock it first, so it cannot be changed from two places at once.]),
  ("3", [Flip the bit. The page then asks for the new remainder and draws it.]))

== What Rust does not prove

Rust's compiler checks types and memory, not ideas. It cannot tell that a threshold is badly chosen or that a formula is
wrong. The two worst bugs in this receiver were in perfectly valid Rust: a message that ended in the wrong rhythm hid the next one, and data
bits sometimes interrupted a good message. Measuring found them, not the compiler.

// ---------------------------------------------------------------- 6
#chapter("The circuit", "I trust the Rust version", "I know why the circuit agrees")
#metadata("circuit") <circuit>

The circuit takes one 8-bit sample on each tick of its clock. It stores no recordings and never goes back. A message comes out
four ticks after its last sample.

#block(width: 100%, above: 10pt, below: 10pt, {
  set par(justify: false); set text(hyphenate: false)
  let card(name, words) = block(fill: teal, radius: 1mm, inset: 6pt, width: 100%, height: 18mm, { head(name, size: 9.4pt, fill: sun); linebreak(); text(font: "Jost", size: 8pt, fill: white, words) })
  grid(columns: (1fr, 5mm, 1fr, 5mm, 1fr), align: horizon,
    card("Preamble detector", "Has a message begun?"), align(center, head[→]), card("Bit slicer", "Early or late pulse?"), align(center, head[→]), card("CRC register", "Is anything left over?"))
})

== The same idea, built differently

A program can afford to add up 64 numbers for every new sample. A circuit would need a large and slow pile of adders. So it
keeps a running total. When the window moves by one, only one sample enters and one leaves:

#align(center, block(above: 8pt, below: 8pt, {
  let b(x, c) = box(fill: c, inset: (x: 7pt, y: 5pt), typed(x, size: 11pt))
  grid(columns: 2, column-gutter: 8mm, row-gutter: 6pt, align: horizon,
    [#b("3", coral)#b("5", mist)#b("2", mist)#b("7", mist)], typed("sum 17"),
    [#h(21.5pt)#b("5", mist)#b("2", mist)#b("7", mist)#b("4", sun)], typed("17 + 4 - 3 = 18"))
}))

The Rust model really does add all 64 each time. That is on purpose. Two versions written the same way tend to have the same
bugs, and a comparison between them would show nothing.

The long division shrinks as well. Only the remainder so far matters, so the circuit keeps 24 bits and shifts the
message through them:

#excerpt("rtl/crc24_serial.sv", "always_ff @(posedge clk) begin", 6, lang: "sv", size: 6.1pt)
#by-line(("1", [On every tick of the clock:]), ("2", [a reset clears the register;]),
  ("5", [otherwise shift in one bit and, if a 1 falls off the top, XOR the divisor.]))

A Rust test checks that this form gives the same remainder as the long division at every step.

== Can the comparison fail?

A test that always passes is worth nothing, so I broke the circuit on purpose. Each of the ten faults is a mistake a person
could really make: a limit off by one, a register one bit too small, a counter that forgets to wait. All ten were noticed.

It was not so at first. One fault let the timing of a message slide for 5 samples where the rule says 4. It survived 23.7 million samples, because no signal ever depended on that rule. I added
a signal that does, two aircraft starting at almost the same moment, and then it was caught as well.

== How big is it?

#data-table(columns: (1fr, auto),
  th[On a small FPGA, Lattice ECP5-25F, speed grade 6], th[Result],
  [Logic cells], [468, or 1.9% of the chip],
  [Flip-flops], [761],
  [Fastest clock, three attempts], [92, 93 and 95 MHz],
  [Clock it needs], [8 MHz])

These are estimates from the place-and-route tools (Yosys and nextpnr, `bash syn/run.sh`). The circuit has not run on a real
board. Most of the flip-flops are the window: 64 samples of 8 bits are 512 of them.

// ---------------------------------------------------------------- 7
#chapter("Results", "Does it work?", "I know how well, and how we know")

== How weak can the signal be?

The strength is given in *dB over the noise* (SNR). 3 dB more is twice the power. For every level from 0 to 16 dB, 10,000 random
messages were sent at random moments.

#let data = csv("../../results/detection.csv", row-type: dictionary)
#block(above: 15pt, below: 6pt, breakable: false, {
  let (w, h, left) = (88mm, 46mm, 10mm)
  let x = db => left + db / 16 * w
  let y = rate => h * (1 - rate)
  box(width: 100mm, height: h + 11mm, {
    for i in range(6) {
      place(dx: left, dy: y(i / 5), line(length: w, stroke: 0.5pt + rule))
      place(dx: 0mm, dy: y(i / 5) - 1.6mm, box(width: 8.5mm, align(right, text(font: "Jost", size: 7.6pt, str(i * 20) + "%"))))
    }
    for db in range(0, 17, step: 2) { place(dx: x(db) - 4mm, dy: h + 1.5mm, box(width: 8mm, align(center, text(font: "Jost", size: 7.6pt, str(db))))) }
    place(dx: left, dy: h + 6mm, box(width: w, align(center, text(font: "Jost", size: 8pt, "Signal over noise, dB"))))
    for (key, colour) in (("preamble_found", teal), ("received", brick)) {
      let points = data.map(row => (x(int(row.snr_db)), y(int(row.at(key)) / int(row.trials))))
      place(curve(stroke: 1.8pt + colour, curve.move(points.first()), ..points.slice(1).map(p => curve.line(p))))
      for p in points { place(dx: p.at(0) - 0.7mm, dy: p.at(1) - 0.7mm, circle(radius: 0.7mm, fill: colour)) }
    }
    place(dx: x(0.4), dy: y(0.66), head("start noticed", size: 8.6pt, fill: teal))
    place(dx: x(6.8), dy: y(0.42), head("whole message received", size: 8.6pt, fill: brick))
  })
})

#data-table(columns: (auto, 1fr, 1fr, 1fr), align: (right, right, right, right),
  th[dB], th[Start noticed], th[Received], th[95% interval],
  ..data.filter(row => int(row.snr_db) in (0, 3, 4, 5, 6, 7, 8, 9, 10, 12)).map(row => {
    let pct(v, d: 2) = { let s = str(calc.round(float(v) * 100, digits: d)); if not s.contains(".") { s += ".00" } else if s.split(".").at(1).len() < 2 { s += "0" }; s }
    ([#row.snr_db], [#pct(int(row.preamble_found) / int(row.trials))%], [#pct(int(row.received) / int(row.trials))%], [#pct(row.received_low) to #pct(row.received_high)])
  }).flatten())

The second curve is steep because all 112 bits must survive. If each bit has only a 0.5% chance of going wrong, just 57% of
messages come through whole.

In 60 seconds of pure noise, 480 million samples, the receiver thought 144 times that a message had started. None of them passed the check.

== What was checked, and how

Three words are easy to mix up. *Proved* means true for every possible case, by mathematics. *Exhaustively tested* means
every case was run. *Randomly tested* means many cases were run and none failed.

#let kind(name, colour) = grid.cell(fill: colour, inset: 7pt, align: center + horizon, par(justify: false, head(name, size: 9pt, fill: white)))
#block(above: 9pt, below: 10pt, breakable: false, grid(columns: (26mm, 1fr), row-gutter: 2pt,
  kind("Proved", wine), grid.cell(fill: mist, inset: 7pt)[Nothing. There is no formal proof in this project.],
  kind("Exhaustively tested", teal), grid.cell(fill: mist, inset: 7pt, { set text(size: 8.6pt); set par(justify: false); [
    - Every single wrong bit (112) and every pair (6,216), on one message. The outcome depends only on which bits are damaged.
    - Every height code in steps of 25 ft (2,048), read, and also written and read back.] }),
  kind("Randomly tested", brick), grid.cell(fill: mist, inset: 7pt, { set text(size: 8.6pt); set par(justify: false); [
    - The circuit against Rust: 212 million samples in 25 files, 392,530 events, with and without pauses. No difference.
    - The strength of the noise, against the textbook formula, at three levels.
    - The table above.] }),
  kind("Compared with printed answers", night), grid.cell(fill: mist, inset: 7pt, { set text(size: 8.6pt); set par(justify: false); [
    - Four published messages: callsign, height, ground speed and airspeed.] })))

#stub("Same is not good")[The circuit and the model agreeing shows only that they behave alike. If the idea were bad, both would be bad in
the same way. That is why the chart matters as well.]

// ---------------------------------------------------------------- 8
#chapter("Limits and fixes", "Something looks wrong", "I know if it is me or the project")
#metadata("limits") <limits>

== What it cannot do

- *Only simulated signals.* Overlapping aircraft, reflections, sloped pulse edges and drifting transmitter clocks are left out. Real
  reception would be worse than the chart.
- *No positions.* Latitude and longitude are sent in a compressed form that is not decoded here. Nor are heights in the older Gillham
  code, messages from the ground, status messages and the short 56-bit messages.
- *It rejects, it does not repair.* One wrong bit costs the whole message.
- *It cannot use a cheap radio stick yet.* The design wants 8 million samples a second, more than an RTL-SDR dongle can deliver.
- *No real hardware so far.* Size and speed are tool estimates.

#stub("What would come next")[Real recordings. A cheap radio stick gives about 2 million samples a second, so each bit would have
2 samples in place of 8, and the detector would need a new shape and a new chart.]

#pagebreak()
== If something goes wrong

#data-table(columns: (34mm, 1fr),
  th[You see], th[Try this],
  [“The model is not built yet”], [You opened `ui/index.html` from a fresh copy. Run `cargo run --bin build_ui` in the `model` folder, then reload.],
  [`can't find crate for std` while building the page], [The browser part of Rust is missing: `rustup target add wasm32-unknown-unknown`],
  [`could not find Cargo.toml`], [You are in the wrong folder. The Rust commands run inside `model`.],
  [A plane stays “lost”], [Drag it left of the 100 km post and turn the radio noise down to calm.],
  [The planes do not move], [Your system asks for less motion, so they start still. Press “Let the planes fly”.],
  [My callsign is refused], [ADS-B has room for 8 characters: A to Z, 0 to 9 and spaces. Nothing else has a code.],
  [`verilator: command not found`], [Load the OSS CAD Suite first: `source environment` in its folder.],
  [Your own circles are not exactly on the line], [They should not be. With 100 messages, luck moves the result by several points.])

== Where to ask

Open an issue at #link("https://github.com/HiteshPranav267/adsb-decoder/issues")[github.com/HiteshPranav267/adsb-decoder]. Say what you did, what you expected
and what happened. The longer story, with the maths by hand and questions to test yourself, is in `docs/notes.md`.

// ---------------------------------------------------------------- 9
#chapter("Quick guide", "I read this last month", "I remember")
#metadata("quick") <quick>

#let mini(title, body) = block(fill: mist, radius: 1mm, inset: 8pt, width: 100%, breakable: false, { head(title, size: 10.5pt, fill: brick); v(-2pt); set text(size: 8.2pt); set par(justify: false, leading: 4.6pt, spacing: 5pt); show raw: set text(size: 0.94em); body })
#grid(columns: (1fr, 1fr), gutter: 3mm,
  mini("Play")[Open the live page. Right is further, up is higher. Tap a dotted word for its meaning.],
  mini("One message")[112 bits: format 5, capability 3, address 24, contents 56, check 24. It lasts 120 µs with its preamble.],
  mini("One bit")[1 µs. Early pulse is 1, late pulse is 0. Eight samples: first four against last four.],
  mini("The check")[Leading bit 1: XOR the divisor. Leading bit 0: move on. Nothing left over: pass.],
  grid.cell(colspan: 2, mini("In the model folder")[
    #grid(columns: (auto, 1fr), column-gutter: 8pt, row-gutter: 5pt,
      `cargo test`, [all 45 tests], `cargo run --bin build_ui`, [build the page, then open `ui/index.html`],
      `cargo run --bin decode -- <28 hex digits>`, [read one message], `cargo run --release --bin sweep`, [measure the chart again])]),
  grid.cell(colspan: 2, mini("In the project folder, on Linux or WSL")[
    #grid(columns: (auto, 1fr), column-gutter: 8pt, row-gutter: 5pt,
      `bash tb/run.sh`, [circuit against Rust], `bash tb/mutants.sh`, [plant ten faults], `bash syn/run.sh`, [size and speed on an FPGA])]),
  grid.cell(colspan: 2, mini("Numbers worth remembering")[
    Half of all messages arrive at about 6 dB (53.5%), nearly all at 9 dB (99.5%). 212 million samples compared, 0 differences. 10 of 10 faults caught. 468 logic cells.]))

// ---------------------------------------------------------------- 10
#chapter("Words", "What was that again?", "Ah, right")

#let word(name, body) = block(above: 6pt, below: 6pt, breakable: false, grid(columns: (26mm, 1fr), column-gutter: 3mm, align(left, { set par(justify: false); head(name, size: 9.6pt, fill: teal) }), text(size: 8.4pt, body)))
#word("ADS-B")[Automatic Dependent Surveillance, Broadcast. The announcements that aircraft make about themselves by radio.]
#word("Callsign")[The name a flight uses on the radio, up to 8 characters.]
#word("CRC")[Cyclic redundancy check. Extra bits worked out from the rest of a message, so the receiver can notice damage.]
#word("dB")[Decibel, a way to compare powers. 3 dB is about twice, 10 dB is ten times, 0 dB is equal.]
#word("Flip-flop")[The part of a circuit that remembers one bit until the next tick of the clock.]
#word("FPGA")[A chip whose circuit can be changed after it is made. A usual place to try out a design.]
#word("Generator")[The fixed number a CRC divides by. Here it is `1FFF409` in hex.]
#word("Hex")[Counting in sixteens, with the digits 0 to 9 and A to F. One hex digit is four bits.]
#word("ICAO address")[A 24-bit number that belongs to one aircraft.]
#word("Knot, kt")[One nautical mile an hour, or 1.852 km/h.]
#word("Preamble")[The four pulses in front of every message that say “it starts here”.]
#word("Remainder")[What is left after the division. 0 means the check passed.]
#word("Sample")[One measurement of the signal strength, from 0 to 255.]
#word("SNR")[Signal-to-noise ratio: how much stronger a pulse is than the noise. Usually given in dB.]
#word("SystemVerilog")[A language for describing circuits, and for testing them.]
#word("Verilator")[A program that turns a SystemVerilog circuit into a fast simulation.]
#word("WebAssembly")[A format that lets a browser run programs written in Rust, C++ and other languages.]
#word("XOR")[1 if two bits differ, 0 if they are the same.]

// ---------------------------------------------------------------- back cover
#page(margin: 0mm, footer: none, background: image("back.svg", width: 128mm, height: 235mm))[
  #place(dx: 14mm, dy: 66mm, box(width: 100mm, fill: white, radius: 1.6mm, clip: true, grid(columns: (1fr, 23mm),
    box(inset: 6mm, width: 100%, {
      text(font: "Yellowtail", size: 25pt, fill: brick)[One try each.]
      v(1mm)
      set text(font: "Jost", size: 10pt, fill: night); set par(justify: false, leading: 5pt)
      [Aircraft never stop saying who they are. Each message is 112 bits, gone in 120 microseconds, and nobody can ask for it again.
      
      This book shows how a small receiver finds it, reads it and decides whether to believe it, first as a Rust program and then as a circuit.
      
      Bring curiosity. Leave the cat at home.]
    }),
    grid.cell(stroke: (left: (paint: night, thickness: 1.2pt, dash: "dashed")), align: center + horizon, rotate(-90deg, reflow: true, pulses(26, width: 46mm, height: 9mm))))))
  #place(bottom + left, dx: 14mm, dy: -6mm, text(font: "Jost", size: 9pt, fill: white)[Say again? The ADS-B decoder. First edition, December 2026.])
]
