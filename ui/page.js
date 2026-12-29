// This file only draws. Every bit, field value and remainder is asked from the Rust
// model (the functions starting with ui_), so the page cannot disagree with the tests.
// sky.js draws the first tab, guide.js the missions.

const $ = id => document.getElementById(id);

// Same order as FIELDS in message.rs. TC sits inside ME.
const FIELD_TEXT = [
  { name: "DF, downlink format", short: "downlink format", note: "bits 1-5" },
  { name: "CA, capability", short: "capability", note: "bits 6-8" },
  { name: "ICAO address", short: "ICAO address", note: "bits 9-32, hex", hex: 6 },
  { name: "ME, message", short: "contents", note: "bits 33-88, hex", hex: 14 },
  { name: "PI, parity", short: "parity", note: "bits 89-112, hex", hex: 6 },
  { name: "TC, type code", short: "type code, inside ME", note: "bits 33-37, inside ME" },
];
const STRIP_ORDER = [0, 1, 2, 5, 3, 4];

let model;            // the functions exported by Rust
let mode = "real";
let lastGoodHex = ""; // so leaving the warm-up always has a valid message to show
let step = 0;         // how many division steps have been done
let timer = null;     // set while playing
let focusBit = 1;     // the one bit reachable with Tab
let bitRows = [];      // the same bits are shown on two tabs, one list of buttons each
let rows = {};        // tape cells, by row
let seed = 1;         // which noise to use next
let livePoints = [];  // results of trials run in the page
let trace = [];       // detector values for every sample of the last signal
let currentPage = "sky";
let signalDb = 7;     // strength of the signal on "The signal"
let radioStale = true; // the bits were changed since the signal was drawn
let story = "";       // where the message on screen came from

const cell = (tag, text = "", cls = "") => {
  const node = document.createElement(tag);
  node.textContent = text;
  node.className = cls;
  return node;
};
const fieldClass = bit =>
  mode === "real" ? "f" + model.ui_field_of_bit(bit) : bit <= model.ui_steps() ? "data" : "f4";
const fieldName = bit =>
  mode === "real" ? FIELD_TEXT[model.ui_field_of_bit(bit)].short : bit <= model.ui_steps() ? "data" : "parity";

// Rust prepares a string and returns its length. Copy the bytes out of its memory.
function textFrom(prepare) {
  const length = prepare();
  return new TextDecoder().decode(new Uint8Array(model.memory.buffer, model.ui_text_address(), length));
}

function typeText(text) {
  model.ui_type_clear();
  for (const ch of text) model.ui_type_char(ch.codePointAt(0));
}

// ---------- building the page for a new message ----------

function build() {
  const total = model.ui_total_bits();
  bitRows = [...document.querySelectorAll(".bits")].map(box => {
    const buttons = [];
    let group;
    box.replaceChildren();
    for (let bit = 1; bit <= total; bit++) {
      if (bit % 8 === 1) box.append(group = cell("div", "", "byte"));
      const button = cell("button");
      button.type = "button";
      button.dataset.bit = bit;
      group.append(button);
      buttons[bit] = button;
    }
    return buttons;
  });
  for (const [name, label] of [["position", "Bit"], ["before", "Before"], ["generator", "Generator"], ["after", "After"]]) {
    rows[name] = [];
    $("row-" + name).replaceChildren(cell("span", label, "name"));
    for (let bit = 1; bit <= total; bit++) $("row-" + name).append(rows[name][bit] = cell("span"));
  }
  for (let bit = 1; bit <= total; bit++) {
    if (bit === 1 || bit % 8 === 0 || total < 8) rows.position[bit].textContent = bit;
  }
  $("step").max = model.ui_steps();
  focusBit = 1;
  $("about-bit").textContent = story;
  $("tiny-intro").hidden = mode === "real";
  radioStale = true;
  goTo(0);
}

function loadReal() {
  typeText($("hex").value);
  const result = model.ui_load_typed();
  const kind = result >>> 16, detail = result & 0xFFFF;
  $("error").textContent =
    kind === 1 ? `Character ${detail} is not a hex digit. Use 0-9 and A-F only.` :
    kind === 2 ? `A message is 28 hex digits, but this has ${detail}.` : "";
  $("hex").setAttribute("aria-invalid", kind !== 0);
  if (kind === 0) { mode = "real"; lastGoodHex = $("hex").value; pause(); build(); }
}

function loadTiny() {
  mode = "tiny";
  story = "";
  pause();
  model.ui_load_tiny();
  build();
}

/** Every tab but "The check" needs the real message back after the warm-up. */
function leaveWarmUp() {
  if (mode === "real") return;
  document.querySelector("[value=real]").checked = true;
  $("hex").value = lastGoodHex;
  loadReal();
}

/** Open a message the tower just dealt with. The same seed repeats the same noise. */
function takeApart(name, message) {
  $("hex").value = message.hex;
  document.querySelector("[value=real]").checked = true;
  story = "";
  loadReal();
  signalDb = message.snr;
  seed = message.seed;
  send();
  showPage("message");
  $("about-bit").textContent =
    message.outcome === 0 ? `The tower heard nothing here. These are the bits ${name} sent.` :
    message.wrong ? `From ${name}. The dark bits were damaged on the way.` :
    `From ${name}, exactly as the tower received it.`;
}

// ---------- drawing the current state ----------

function draw() {
  drawStrip();
  drawBits();
  drawDivision();
  drawVerdict();
  if (mode === "real") { drawDecision(); drawContents(); }
}

function drawStrip() {
  if (mode === "real") {
    $("strip").replaceChildren(...STRIP_ORDER.map(i => {
      const { name, note, hex } = FIELD_TEXT[i];
      const value = model.ui_field_value(i); // a BigInt
      const box = cell("div", "", "f" + i);
      const dd = cell("dd", hex ? value.toString(16).toUpperCase().padStart(hex, "0") : value.toString());
      dd.append(cell("small", note));
      box.append(cell("dt", name), dd);
      return box;
    }));
  }
  $("not-adsb").hidden = mode !== "real" || Boolean(model.ui_is_adsb());
}

function countFlips() {
  let flips = 0;
  for (let bit = 1; bit <= model.ui_total_bits(); bit++) flips += model.ui_was_flipped(bit);
  return flips;
}

function drawBits() {
  for (const buttons of bitRows) buttons.forEach((button, bit) => {
    const value = model.ui_bit(bit), flipped = model.ui_was_flipped(bit);
    button.textContent = value;
    button.className = [fieldClass(bit), value ? "one" : "", flipped ? "flipped" : ""].join(" ");
    button.tabIndex = bit === focusBit ? 0 : -1;
    button.setAttribute("aria-label", `Bit ${bit}, ${fieldName(bit)}, value ${value}${flipped ? ", damaged" : ""}`);
  });
  const flips = countFlips();
  document.querySelectorAll(".undo").forEach(button => button.disabled = flips === 0);
}

/** What the tower does with the bits as they are now. */
function drawDecision() {
  const zero = model.ui_partial_remainder(model.ui_steps()) === 0, flips = countFlips();
  const accepted = zero && Boolean(model.ui_is_adsb());
  const bits = `${flips} bit${flips === 1 ? " is" : "s are"} wrong`;
  const [word, why] =
    accepted && flips ? ["Accepted, and that is a mistake", `${bits}, but the check still comes out as zero. It cannot see damage shaped like its own divisor.`] :
    accepted ? ["Accepted", "The check comes out as zero, so the tower trusts this message."] :
    zero ? ["Thrown away", "The check comes out as zero, but this is not an ADS-B format."] :
    flips ? ["Thrown away", `${bits}, and the check noticed. It does not say where the damage is, only that something is wrong.`] :
    ["Thrown away", "The check does not come out as zero."];
  $("decision").className = "stamp " + (accepted ? "pass" : "fail");
  $("decision").firstElementChild.textContent = word;
  $("decision").lastElementChild.textContent = why;
}

function drawDivision() {
  const steps = model.ui_steps(), total = model.ui_total_bits();
  const parity = total - steps;
  const shown = Math.max(step, 1);           // before the first step, preview step 1
  const lead = model.ui_work_bit(shown - 1, shown);
  for (let bit = 1; bit <= total; bit++) {
    const before = model.ui_work_bit(shown - 1, bit);
    const after = model.ui_work_bit(shown, bit);
    const inWindow = bit >= shown && bit <= shown + parity;
    rows.before[bit].textContent = before;
    rows.before[bit].className = bit === shown ? "lead" : bit < shown ? "done" : "";
    rows.generator[bit].textContent = !inWindow ? "" : lead ? model.ui_generator_bit(shown, bit) : "·";
    rows.generator[bit].className = lead ? "" : "skip";
    rows.after[bit].textContent = step === 0 ? "" : after;
    rows.after[bit].className = step === 0 ? "" : [
      before !== after ? "changed" : bit <= step ? "done" : "",
      bit > step && inWindow ? "rem" : ""].join(" ");
  }
  $("step").value = step;
  $("step-label").textContent = `Step ${step} of ${steps}`;
  $("explain").textContent =
    step === 0 ? `Start at bit 1. If the leading bit is 1, XOR the ${parity + 1}-bit generator under it. If it is 0, skip. Then move one place right.`
    : lead ? `Bit ${step} is 1, so XOR the generator in. That turns bit ${step} into 0 and changes the bits marked in yellow.`
    : `Bit ${step} is already 0, so there is nothing to cancel. Skip it.`;
  $("back").disabled = $("start").disabled = step === 0;
  $("next").disabled = $("end").disabled = step === steps;

  // Keep the generator in view. Only the tape scrolls, never the page.
  $("tape").scrollLeft = (shown - 3) * rows.before[1].offsetWidth;
}

function drawVerdict() {
  const steps = model.ui_steps(), parity = model.ui_total_bits() - steps;
  const value = model.ui_partial_remainder(step);
  const done = step === steps;
  const flips = countFlips();
  const text = mode === "real" ? value.toString(16).toUpperCase().padStart(6, "0") + " hex"
                               : value.toString(2).padStart(parity, "0");
  $("verdict").className = "stamp " + (!done ? "" : value === 0 ? "pass" : "fail");
  $("verdict-word").textContent = !done ? "Not finished" : value === 0 ? "Nothing left over" : "Something left over";
  $("verdict-value").textContent = (done ? "remainder " : "remainder so far ") + text;
  $("verdict-note").textContent =
    !done ? "Only the value after the last step counts." :
    value !== 0 ? "At least one bit is wrong. The receiver throws the message away." :
    flips ? `${flips} bits are wrong, yet the remainder is still zero. The damage is itself a multiple of the generator, so the CRC cannot see it.` :
    "The message passes the check.";
}

// ---------- radio ----------

function send() {
  const received = Boolean(model.ui_transmit(signalDb, seed));
  pause();
  goTo(0);
  radioStale = false;
  $("snr").value = signalDb;
  $("snr-label").textContent = `${signalDb.toFixed(1)} dB`;
  const wrong = countFlips();
  const sentAt = model.ui_true_start().toFixed(2), foundAt = model.ui_locked_at();
  const offTime = Math.abs(foundAt - model.ui_true_start()) > 2;
  $("radio-result").textContent =
    !received ? "Nothing received. The preamble was lost in the noise." :
    offTime ? `The receiver was fooled. It started at sample ${foundAt}, but the message began at ${sentAt}. ${wrong} of 112 bits are wrong.` :
    `Preamble found at sample ${foundAt} (really ${sentAt}). ` + (wrong === 0
      ? "All 112 bits are right." : `${wrong} of 112 bits ${wrong === 1 ? "is" : "are"} wrong, marked in red.`);
  trace = textFrom(model.ui_detector_trace).trim().split("\n").map(line => line.split("\t").map(Number));
  $("probe").max = trace.length - 1;
  $("probe").value = received ? foundAt + 63 : 0;
  drawWave();
  drawRegisters();
  scrollToStart();
}

function scrollToStart() {
  const found = model.ui_locked_at();
  $("wave-box").scrollLeft = Math.max(0, (found >= 0 ? found : model.ui_true_start()) * 3 - 30);
}

function drawRegisters() {
  const sample = Number($("probe").value);
  const [on, total, blind, busy, best, bits, balance, crc, event] =
    textFrom(() => model.ui_registers(sample)).split("\t");
  const [left, right] = trace[sample];
  $("probe-label").textContent = `After sample ${sample}`;
  const boxes = [["on", on], ["total", total], ["5 x on", left], ["2 x total", right],
    ["best score", busy === "true" ? best : "-"], ["bits so far", busy === "true" ? bits : "-"],
    ["half 1 - half 2", busy === "true" ? balance : "-"], ["CRC register", busy === "true" ? crc : "-"]];
  $("registers").replaceChildren(...boxes.map(([name, value]) => {
    const box = cell("div");
    box.append(cell("dt", name), cell("dd", value));
    return box;
  }));
  $("probe-note").textContent =
    event === "start" ? "This sample starts reception, or restarts it with a better match." :
    event === "done" ? "This sample completes bit 112. The message goes out and the slicer stops." :
    busy === "true" ? `Receiving bit ${Number(bits) + 1}.` + (left > right ? " This looks like a preamble too, but it is not better enough to interrupt." : "") :
    blind > 0 ? `Waiting ${blind} more samples, until the old message has left the window.` :
    "Idle, looking for a preamble.";
}

function drawWave() {
  const samples = new Uint8Array(model.memory.buffer, model.ui_samples_address(), model.ui_samples_length());
  const tallest = Math.max(...samples); // always fill the box, so noise shrinks as the signal grows
  const wide = 3, high = 128, found = model.ui_locked_at();
  const canvas = $("wave"), draw = canvas.getContext("2d");
  canvas.width = samples.length * wide;
  const probe = Number($("probe").value), low = 90; // height of the detector plot
  canvas.height = high + 26 + low;
  draw.fillStyle = "#fff";
  draw.fillRect(0, 0, canvas.width, canvas.height);
  draw.font = "15px 'Courier Prime', monospace";
  draw.textAlign = "center";
  const preamble = [0, 2, 7, 9]; // chips with a pulse, only used for colouring
  samples.forEach((value, i) => {
    const chip = Math.floor((i - found) / 4), bit = Math.floor((chip - 16) / 2) + 1;
    let colour = "#c3ced0";
    if (found >= 0 && preamble.includes(chip)) colour = "#e2583e";
    if (found >= 0 && bit >= 1 && bit <= 112 && chip % 2 === 1 - model.ui_bit(bit)) colour = "#0f5560";
    const height = Math.max(1, value * high / tallest);
    draw.fillStyle = colour;
    draw.fillRect(i * wide, high - height, wide - 1, height);
  });
  for (let bit = 1; found >= 0 && bit <= 112; bit++) {
    const left = (found + 64 + (bit - 1) * 8) * wide;
    if (model.ui_was_flipped(bit)) {
      draw.fillStyle = "#a3123a";
      draw.fillRect(left, high + 3, 8 * wide - 1, 20);
    }
    draw.fillStyle = model.ui_was_flipped(bit) ? "#fff" : "#0b3139";
    draw.fillText(model.ui_bit(bit), left + 4 * wide, high + 18);
  }
  canvas.setAttribute("aria-label", "Signal strength over 144 microseconds. " + $("radio-result").textContent);
  // The two sides of the detector's comparison, on a shared scale.
  const peak = Math.max(...trace.map(([left, right]) => Math.max(left, right)));
  [[1, "#93a3a6"], [0, "#e2583e"]].forEach(([side, colour]) => {
    draw.strokeStyle = colour;
    draw.lineWidth = 2;
    draw.beginPath();
    trace.forEach((values, i) => draw.lineTo((i + 0.5) * wide, canvas.height - 3 - values[side] * (low - 8) / peak));
    draw.stroke();
  });
  draw.fillStyle = "#a3123a";
  draw.fillRect(probe * wide, 0, 1, canvas.height); // the probe
}

// ---------- many trials ----------

const recorded = () => DETECTION_CSV.trim().split("\n").slice(1).map(line => {
  const [snr, , trials, found, received] = line.split(",").map(Number);
  return { snr, trials, found, received };
});

function runTrials(snr) {
  model.ui_run_trials(snr, 100, seed++);
  const point = { snr, trials: 100, found: model.ui_trials_found(), received: model.ui_trials_received() };
  livePoints.push(point);
  drawChart();
  missionEvent("trials", point);
  return point;
}

function drawChart() {
  const data = recorded(), last = data.at(-1).snr;
  const x = snr => 50 + snr * 640 / last, y = rate => 310 - 280 * rate;
  let svg = `<svg viewBox="0 0 720 370" role="img" aria-label="Share of messages found and received against signal-to-noise ratio">`;
  for (let i = 0; i <= 5; i++) {
    svg += `<path d="M50 ${y(i / 5)}H690" stroke="#c3ced0"/><text x="42" y="${y(i / 5) + 5}" text-anchor="end">${i * 20}%</text>`;
  }
  for (const { snr } of data) if (snr % 2 === 0) svg += `<text x="${x(snr)}" y="332" text-anchor="middle">${snr}</text>`;
  svg += `<text x="370" y="360" text-anchor="middle">Signal-to-noise ratio (dB)</text>`;
  for (const [key, colour, label, at, anchor] of [
    ["found", "#0f6b73", "preamble found", [3.4, 0.6], "end"],
    ["received", "#c8412a", "whole message received", [7, 0.45], "start"]]) {
    svg += `<path fill="none" stroke="${colour}" stroke-width="2" d="M${data.map(p => `${x(p.snr)} ${y(p[key] / p.trials)}`).join("L")}"/>`;
    svg += `<text x="${x(at[0])}" y="${y(at[1])}" fill="${colour}" text-anchor="${anchor}">${label}</text>`;
    for (const p of livePoints) svg += `<circle cx="${x(p.snr)}" cy="${y(p[key] / p.trials)}" r="5" fill="none" stroke="${colour}" stroke-width="2"/>`;
  }
  $("chart-box").innerHTML = svg + "</svg>";
}

function drawAgreement() {
  const lines = COSIM_CSV.trim().split("\n").slice(1).map(line => line.split(","));
  const sum = column => lines.reduce((total, line) => total + Number(line[column]), 0).toLocaleString("en");
  const different = lines.filter(line => line[5] !== "yes").length;
  $("agree-summary").textContent = `Recorded result: the circuit and the Rust receiver were given the same ` +
    `${sum(1)} samples in ${lines.length} files. They reported ${sum(2)} starts and ${sum(3)} messages, ` +
    (different === 0 ? "with no difference in any time, score, bit or remainder." : `and ${different} files differ.`);
  $("agree-rows").replaceChildren(...lines.map(line => {
    const row = cell("tr");
    row.append(...line.map((value, i) => cell("td", i > 0 && i < 5 ? Number(value).toLocaleString("en") : value.replaceAll("_", " "))));
    return row;
  }));
}

function connectTrials() {
  drawAgreement();
  $("recorded-trials").textContent = recorded()[0].trials.toLocaleString("en");
  for (const { snr } of recorded()) $("odds-snr").append(new Option(snr + " dB", snr, snr === 6, snr === 6));
  $("run-one").addEventListener("click", () => {
    const guess = Number($("guess").value), { snr, found, received } = runTrials(Number($("odds-snr").value));
    const off = Math.abs(guess - received);
    $("odds-result").textContent = `${received} of 100 arrived at ${snr} dB, and you guessed ${guess}. ` +
      (off <= 3 ? "Spot on. " : off <= 15 ? "Close. " : "") + `The tower noticed the start of ${found} of them.`;
  });
  $("run-all").addEventListener("click", () => {
    recorded().forEach(({ snr }) => runTrials(snr));
    $("odds-result").textContent = "Done. Do your circles land on the lines?";
  });
  $("run-noise").addEventListener("click", () => {
    const count = model.ui_false_preambles(1, seed++);
    $("odds-result").textContent = `With nobody transmitting, the tower thought it heard ${count} message${count === 1 ? "" : "s"} start in 1 second (8 million samples).`;
  });
  $("guess").addEventListener("input", showGuess);
  showGuess();
  drawFaults();
  drawChart();
}

const showGuess = () => $("guess-value").textContent = `${$("guess").value} of 100`;

// In plain words, what each deliberate fault does. The names are those in results/mutants.txt.
const FAULT_WORDS = {
  "one preamble tap off by one": "One of the places where the circuit looks for a pulse is a sample too early or late.",
  "threshold > becomes >=": "The preamble test accepts a signal exactly on the limit.",
  "running total one bit too narrow": "The register for the running total is too small for the largest signals.",
  "a tie between halves reads as 1": "When both halves of a bit are equally strong, it reads 1, not 0.",
  "settling lasts 5 samples, not 4": "The timing may slide for one sample too long after a start.",
  "one generator bit wrong": "One bit of the number the check divides by is wrong.",
  "blind for 62 samples, not 63": "After a message, the circuit starts listening one sample too soon.",
  "restart needs 1.5x or equal": "A rival preamble that is exactly 1.5 times better is allowed to interrupt.",
  "format check looks for 16, not 17": "The final check looks for the wrong kind of message.",
  "blind counter ignores in_valid": "One counter keeps counting while there is no new sample.",
};

function drawFaults() {
  const total = COSIM_CSV.trim().split("\n").length - 1;
  const faults = MUTANTS_TXT.split("\n").map(line => line.match(/^(.*?) {2,}(.*?) +\((\d+) files differ\)/)).filter(Boolean);
  $("faults").replaceChildren(...faults.map(([, result, name, files]) => {
    const button = cell("button", name[0].toUpperCase() + name.slice(1));
    button.type = "button";
    button.setAttribute("aria-pressed", false);
    button.addEventListener("click", () => {
      for (const other of $("faults").children) other.setAttribute("aria-pressed", other === button);
      $("fault-result").textContent = `${FAULT_WORDS[name] ?? ""} ${result === "caught" ? "Noticed" : "Not noticed"}: ` +
        `${files} of the ${total} signal files came out different.`;
    });
    return button;
  }));
}

function drawContents() {
  $("headline").textContent = textFrom(model.ui_headline);
  $("distrust").hidden = model.ui_partial_remainder(model.ui_steps()) === 0 && Boolean(model.ui_is_adsb());
  $("working").replaceChildren(...textFrom(model.ui_explain).trim().split("\n").map(line => {
    const [start, len, name, meaning] = line.split("\t");
    const first = Number(start), last = first + Number(len) - 1;
    let sent = "";
    for (let bit = first; bit <= last; bit++) sent += model.ui_bit(bit);
    const row = cell("tr");
    row.append(cell("td", first === last ? first : `${first}-${last}`), cell("td", name));
    row.append(cell("td", `${sent}${len > 1 && len <= 12 ? " = " + parseInt(sent, 2) : ""}`), cell("td", meaning));
    return row;
  }));
}

// ---------- controls ----------

function goTo(newStep) {
  step = Math.min(Math.max(newStep, 0), model.ui_steps());
  if (step === model.ui_steps()) pause();
  draw();
}
function pause() {
  clearInterval(timer);
  timer = null;
  $("play").textContent = "Play";
}
function play() {
  if (step === model.ui_steps()) goTo(0);
  timer = setInterval(() => goTo(step + 1), Number($("speed").value));
  $("play").textContent = "Pause";
}
function afterDamage(text) {
  radioStale = true;
  draw();
  $("about-bit").textContent = text;
  missionEvent("bits", { flips: countFlips(), passes: model.ui_partial_remainder(model.ui_steps()) === 0 });
}
function flip(bit) {
  model.ui_flip(bit);
  afterDamage(`Bit ${bit} (${fieldName(bit)}) is now ${model.ui_bit(bit)}.`);
}
function moveFocus(bit, box) {
  focusBit = Math.min(Math.max(bit, 1), model.ui_total_bits());
  drawBits();
  box.querySelector(`[data-bit="${focusBit}"]`).focus();
}

function connect() {
  $("entry").addEventListener("submit", event => { event.preventDefault(); story = ""; loadReal(); });
  document.querySelectorAll("[data-hex]").forEach(button =>
    button.addEventListener("click", () => { $("hex").value = button.dataset.hex; story = ""; loadReal(); }));
  document.querySelectorAll("[name=mode]").forEach(radio =>
    radio.addEventListener("change", () => {
      if (radio.value === "tiny") return loadTiny();
      $("hex").value = lastGoodHex;
      loadReal();
    }));

  document.querySelectorAll(".bits").forEach(box => {
    box.addEventListener("click", event => {
      const bit = Number(event.target.dataset.bit);
      if (bit) { focusBit = bit; flip(bit); }
    });
    box.addEventListener("keydown", event => {
      const move = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -8, ArrowDown: 8, Home: -999, End: 999 }[event.key];
      if (move) { event.preventDefault(); moveFocus(focusBit + move, box); }
    });
  });
  document.querySelectorAll(".undo").forEach(button => button.addEventListener("click", () => {
    model.ui_undo_flips();
    afterDamage("Back to the bits that were sent.");
  }));
  document.querySelectorAll(".sneaky").forEach(button => button.addEventListener("click", () => {
    model.ui_undo_flips();
    model.ui_flip_generator(Math.ceil(model.ui_steps() / 2));
    afterDamage("The dark bits were flipped, in the pattern of the divisor.");
  }));

  // Moving the slider keeps the same noise and makes the signal stronger or weaker.
  $("snr").addEventListener("input", () => { signalDb = Number($("snr").value); send(); });
  $("send").addEventListener("click", () => { seed++; send(); });
  connectTrials();
  $("probe").addEventListener("input", () => {
    drawWave();
    drawRegisters();
    const box = $("wave-box"), at = Number($("probe").value) * 3; // keep the probe in view
    if (at < box.scrollLeft || at > box.scrollLeft + box.clientWidth) box.scrollLeft = at - box.clientWidth / 2;
  });
  $("wave").addEventListener("click", event => {
    $("probe").value = Math.floor(event.offsetX / 3);
    drawWave();
    drawRegisters();
  });

  $("play").addEventListener("click", () => timer ? pause() : play());
  $("speed").addEventListener("change", () => { if (timer) { pause(); play(); } });
  $("next").addEventListener("click", () => { pause(); goTo(step + 1); });
  $("back").addEventListener("click", () => { pause(); goTo(step - 1); });
  $("start").addEventListener("click", () => { pause(); goTo(0); });
  $("end").addEventListener("click", () => { pause(); goTo(model.ui_steps()); });
  $("step").addEventListener("input", () => { pause(); goTo(Number($("step").value)); });
}

// ---------- tabs ----------

const PAGES = ["sky", "message", "signal", "division", "range", "tested"];

function showPage(name) {
  currentPage = name;
  document.body.dataset.page = name;
  if (scrollY > $("tabs").offsetTop) scrollTo(0, 0);
  for (const page of PAGES) {
    $(page + "-page").hidden = page !== name;
    $("tab-" + page).setAttribute("aria-selected", page === name);
    $("tab-" + page).tabIndex = page === name ? 0 : -1;
  }
  if (name !== "division") { pause(); leaveWarmUp(); }
  if (name === "signal") { if (radioStale) send(); else scrollToStart(); } // show the signal, not damage done by hand
  if (name === "division") drawDivision(); // scrolling needs the tape on screen
  history.replaceState(null, "", name === "sky" ? location.pathname + location.search : "#" + name);
  drawMission();
}

function connectTabs() {
  $("tabs").addEventListener("click", event => {
    const page = event.target.dataset.page;
    if (page) showPage(page);
  });
  $("tabs").addEventListener("keydown", event => {
    const move = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!move) return;
    event.preventDefault();
    const page = PAGES[(PAGES.indexOf(currentPage) + move + PAGES.length) % PAGES.length];
    showPage(page);
    $("tab-" + page).focus();
  });
}

if (typeof MODEL_WASM === "undefined") {
  $("build-error").hidden = false;
} else {
  const bytes = Uint8Array.from(atob(MODEL_WASM), ch => ch.charCodeAt(0));
  WebAssembly.instantiate(bytes).then(({ instance }) => {
    model = instance.exports;
    connect();
    connectTabs();
    document.querySelector("[value=real]").checked = true;
    loadReal();
    connectSky();
    connectGuide();
    const asked = location.hash.slice(1);
    showPage(PAGES.includes(asked) ? asked : "sky");
  });
}
