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
  $("contents").hidden = mode !== "real";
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

function drawContents() {
  if (mode !== "real") return;
  $("headline").textContent = textFrom(model.ui_headline);
  $("distrust").hidden = model.ui_partial_remainder(model.ui_steps()) === 0;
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
