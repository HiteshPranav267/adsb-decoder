// This file only draws. Every bit, field value and remainder is asked from the Rust
// model (the functions starting with ui_), so the page cannot disagree with the tests.

const $ = id => document.getElementById(id);

// Same order as FIELDS in message.rs. TC sits inside ME.
const FIELD_TEXT = [
  { name: "DF, downlink format", short: "downlink format", note: "bits 1-5" },
  { name: "CA, capability", short: "capability", note: "bits 6-8" },
  { name: "ICAO address", short: "ICAO address", note: "bits 9-32, hex", hex: 6 },
  { name: "ME, message", short: "message", note: "bits 33-88, hex", hex: 14 },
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
let bitButtons = [];
let rows = {};        // tape cells, by row
let seed = 1;         // which noise to use next
let livePoints = [];  // results of trials run in the page
let trace = [];       // detector values for every sample of the last signal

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

// ---------- building the page for a new message ----------

function build() {
  const total = model.ui_total_bits();
  $("bits").replaceChildren();
  bitButtons = [];
  let group;
  for (let bit = 1; bit <= total; bit++) {
    if (bit % 8 === 1) $("bits").append(group = cell("div", "", "byte"));
    const button = cell("button");
    button.type = "button";
    button.dataset.bit = bit;
    group.append(button);
    bitButtons[bit] = button;
  }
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
  $("about-bit").textContent = "";
  $("entry").hidden = $("strip").hidden = mode !== "real";
  $("tiny-intro").hidden = mode === "real";
  $("contents").hidden = $("radio").hidden = mode !== "real";
  clearRadio();
  goTo(0);
}

function loadReal() {
  model.ui_type_clear();
  for (const ch of $("hex").value) model.ui_type_char(ch.codePointAt(0));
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
  pause();
  model.ui_load_tiny();
  build();
}

// ---------- drawing the current state ----------

function draw() {
  drawStrip();
  drawBits();
  drawDivision();
  drawVerdict();
  drawContents();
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

function drawBits() {
  let flips = 0;
  bitButtons.forEach((button, bit) => {
    const value = model.ui_bit(bit), flipped = model.ui_was_flipped(bit);
    flips += flipped;
    button.textContent = value;
    button.className = [fieldClass(bit), value ? "one" : "", flipped ? "flipped" : ""].join(" ");
    button.tabIndex = bit === focusBit ? 0 : -1;
    button.title = `Bit ${bit}, ${fieldName(bit)}`;
    button.setAttribute("aria-label", `Bit ${bit}, ${fieldName(bit)}, value ${value}${flipped ? ", flipped" : ""}`);
  });
  $("undo").disabled = flips === 0;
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
  let flips = 0;
  for (let bit = 1; bit <= model.ui_total_bits(); bit++) flips += model.ui_was_flipped(bit);
  const text = mode === "real" ? value.toString(16).toUpperCase().padStart(6, "0") + " hex"
                               : value.toString(2).padStart(parity, "0");
  $("verdict").className = !done ? "" : value === 0 ? "pass" : "fail";
  $("verdict-word").textContent = !done ? "Not finished" : value === 0 ? "Pass" : "Fail";
  $("verdict-value").textContent = (done ? "remainder " : "remainder so far ") + text;
  $("verdict-note").textContent =
    !done ? "Only the value after the last step counts." :
    value !== 0 ? "Something is left over, so at least one bit is wrong. The receiver throws the message away." :
    flips ? `${flips} bits are wrong, yet the remainder is still zero. The damage is itself a multiple of the generator, so the CRC cannot see it.` :
    "Nothing is left over, so the message is accepted.";
}

// ---------- radio ----------

function clearRadio() {
  $("radio-result").textContent = "";
  $("wave-box").hidden = $("wave-key").hidden = $("hardware").hidden = true;
}

function send() {
  const received = Boolean(model.ui_transmit(Number($("snr").value), seed));
  pause();
  goTo(0);
  let wrong = 0;
  for (let bit = 1; bit <= 112; bit++) wrong += model.ui_was_flipped(bit);
  const sentAt = model.ui_true_start().toFixed(2), foundAt = model.ui_locked_at();
  const offTime = Math.abs(foundAt - model.ui_true_start()) > 2;
  $("radio-result").textContent =
    !received ? "No message received: the preamble was lost in the noise. The bits below are still the ones that were sent." :
    offTime ? `The receiver was fooled. It started at sample ${foundAt}, but the message began at ${sentAt}. ${wrong} of 112 bits are wrong.` :
    `Preamble found at sample ${foundAt} (really ${sentAt}). ` + (wrong === 0
      ? "All 112 bits are right." : `${wrong} of 112 bits ${wrong === 1 ? "is" : "are"} wrong, marked below. Does the CRC notice?`);
  trace = textFrom(model.ui_detector_trace).trim().split("\n").map(line => line.split("\t").map(Number));
  $("probe").max = trace.length - 1;
  $("probe").value = received ? foundAt + 63 : 0;
  $("hardware").hidden = false;
  drawWave();
  drawRegisters();
  $("wave-box").scrollLeft = Math.max(0, (received ? foundAt : model.ui_true_start()) * 3 - 30);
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
  $("wave-box").hidden = $("wave-key").hidden = false;
  const samples = new Uint8Array(model.memory.buffer, model.ui_samples_address(), model.ui_samples_length());
  const tallest = Math.max(...samples); // always fill the box, so noise shrinks as the signal grows
  const wide = 3, high = 128, found = model.ui_locked_at();
  const canvas = $("wave"), draw = canvas.getContext("2d");
  canvas.width = samples.length * wide;
  const probe = Number($("probe").value), low = 90; // height of the detector plot
  canvas.height = high + 26 + low;
  draw.fillStyle = "#fff";
  draw.fillRect(0, 0, canvas.width, canvas.height);
  draw.font = "14px Consolas, monospace";
  draw.textAlign = "center";
  const preamble = [0, 2, 7, 9]; // chips with a pulse, only used for colouring
  samples.forEach((value, i) => {
    const chip = Math.floor((i - found) / 4), bit = Math.floor((chip - 16) / 2) + 1;
    let colour = "#c4cdc7";
    if (found >= 0 && preamble.includes(chip)) colour = "#0b57a4";
    if (found >= 0 && bit >= 1 && bit <= 112 && chip % 2 === 1 - model.ui_bit(bit)) colour = "#45544c";
    const height = Math.max(1, value * high / tallest);
    draw.fillStyle = colour;
    draw.fillRect(i * wide, high - height, wide - 1, height);
  });
  for (let bit = 1; found >= 0 && bit <= 112; bit++) {
    const left = (found + 64 + (bit - 1) * 8) * wide;
    if (model.ui_was_flipped(bit)) {
      draw.fillStyle = "#b3261e";
      draw.fillRect(left, high + 3, 8 * wide - 1, 20);
    }
    draw.fillStyle = model.ui_was_flipped(bit) ? "#fff" : "#15211c";
    draw.fillText(model.ui_bit(bit), left + 4 * wide, high + 18);
  }
  canvas.setAttribute("aria-label", "Signal strength over 144 microseconds. " + $("radio-result").textContent);
  // The two sides of the detector's comparison, on a shared scale.
  const peak = Math.max(...trace.map(([left, right]) => Math.max(left, right)));
  [[1, "#8a968f"], [0, "#0b57a4"]].forEach(([side, colour]) => {
    draw.strokeStyle = colour;
    draw.lineWidth = 2;
    draw.beginPath();
    trace.forEach((values, i) => draw.lineTo((i + 0.5) * wide, canvas.height - 3 - values[side] * (low - 8) / peak));
    draw.stroke();
  });
  draw.fillStyle = "#b3261e";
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
  return point;
}

function drawChart() {
  const data = recorded(), last = data.at(-1).snr;
  const x = snr => 50 + snr * 640 / last, y = rate => 310 - 280 * rate;
  let svg = `<svg viewBox="0 0 720 370" role="img" aria-label="Share of messages found and received against signal-to-noise ratio">`;
  for (let i = 0; i <= 5; i++) {
    svg += `<path d="M50 ${y(i / 5)}H690" stroke="#c4cdc7"/><text x="42" y="${y(i / 5) + 5}" text-anchor="end">${i * 20}%</text>`;
  }
  for (const { snr } of data) if (snr % 2 === 0) svg += `<text x="${x(snr)}" y="332" text-anchor="middle">${snr}</text>`;
  svg += `<text x="370" y="360" text-anchor="middle">Signal-to-noise ratio (dB)</text>`;
  for (const [key, colour, label, at, anchor] of [
    ["found", "#0b57a4", "preamble found", [3.4, 0.6], "end"],
    ["received", "#b3261e", "whole message received", [7, 0.45], "start"]]) {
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
    const { snr, found, received } = runTrials(Number($("odds-snr").value));
    $("odds-result").textContent = `At ${snr} dB: ${found} of 100 preambles found, ${received} of 100 messages received. Your runs are the open circles.`;
  });
  $("run-all").addEventListener("click", () => {
    recorded().forEach(({ snr }) => runTrials(snr));
    $("odds-result").textContent = "Done. Your runs are the open circles.";
  });
  $("run-noise").addEventListener("click", () => {
    const count = model.ui_false_preambles(1, seed++);
    $("odds-result").textContent = `With nobody transmitting, the receiver thought it saw ${count} preamble${count === 1 ? "" : "s"} in 1 second (8 million samples).`;
  });
  drawChart();
}

function drawContents() {
  if (mode !== "real") return;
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
function flip(bit) {
  model.ui_flip(bit);
  draw();
  $("about-bit").textContent = `Bit ${bit} (${fieldName(bit)}) is now ${model.ui_bit(bit)}.`;
}
function moveFocus(bit) {
  focusBit = Math.min(Math.max(bit, 1), model.ui_total_bits());
  drawBits();
  bitButtons[focusBit].focus();
}

function connect() {
  $("entry").addEventListener("submit", event => { event.preventDefault(); loadReal(); });
  document.querySelectorAll("[data-hex]").forEach(button =>
    button.addEventListener("click", () => { $("hex").value = button.dataset.hex; loadReal(); }));
  document.querySelectorAll("[name=mode]").forEach(radio =>
    radio.addEventListener("change", () => {
      if (radio.value === "tiny") return loadTiny();
      $("hex").value = lastGoodHex;
      loadReal();
    }));

  $("bits").addEventListener("click", event => {
    const bit = Number(event.target.dataset.bit);
    if (bit) { focusBit = bit; flip(bit); }
  });
  $("bits").addEventListener("keydown", event => {
    const move = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -8, ArrowDown: 8, Home: -999, End: 999 }[event.key];
    if (move) { event.preventDefault(); moveFocus(focusBit + move); }
  });
  $("undo").addEventListener("click", () => {
    model.ui_undo_flips(); $("about-bit").textContent = ""; draw(); });
  $("sneaky").addEventListener("click", () => {
    model.ui_undo_flips();
    model.ui_flip_generator(Math.ceil(model.ui_steps() / 2));
    $("about-bit").textContent = "Flipped the bits where the generator has a 1. Now run the division.";
    draw();
  });

  const showSnr = () => $("snr-label").textContent = `Signal-to-noise ratio: ${$("snr").value} dB`;
  $("snr").addEventListener("input", () => { showSnr(); send(); }); // same noise, stronger or weaker signal
  $("send").addEventListener("click", () => { seed++; send(); });
  showSnr();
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

if (typeof MODEL_WASM === "undefined") {
  $("error").textContent = "The model is not built yet. In the model folder run: cargo run --bin build_ui";
} else {
  const bytes = Uint8Array.from(atob(MODEL_WASM), ch => ch.charCodeAt(0));
  WebAssembly.instantiate(bytes).then(({ instance }) => {
    model = instance.exports;
    connect();
    document.querySelector("[value=real]").checked = true;
    loadReal();
  });
}
