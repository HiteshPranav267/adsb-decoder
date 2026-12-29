// The sky. This file moves aircraft and draws labels. What each aircraft sends, how much
// noise it meets and what the tower makes of it all come from Rust (the ui_sky_ functions).

const KM = { min: 10, max: 260 }, FEET = { min: 1000, max: 40000 };
const KINDS = ["callsign", "altitude", "speed"];
const SKY_SPEED = 4;      // the sky runs four times faster than life
const TICK = 600;         // milliseconds between transmissions

// Invented aircraft with invented addresses. east and north are knots.
const START = [
  { callsign: "RUST1", icao: 0x800A01, km: 62, feet: 26000, east: 430, north: 60, paint: "#e2583e" },
  { callsign: "KITE42", icao: 0x800A02, km: 128, feet: 7000, east: -310, north: 45, paint: "#0f6b73" },
  { callsign: "MANGO7", icao: 0x800A03, km: 176, feet: 35000, east: 455, north: -80, paint: "#d99100" },
];

let planes = [], active, flying, lastFrame = 0, sinceTick = 0, turn = 0, skySeed = 1;
const stillness = matchMedia("(prefers-reduced-motion: reduce)");
const thousands = n => n.toLocaleString("en");
const radioNoise = () => Number($("static-level").value);

// ---------- one transmission ----------

/** Send one message from a plane. Everything after `compose` is the Rust radio link. */
function transmit(plane, kind = plane.nextKind) {
  plane.nextKind = (kind + 1) % 3;
  if (kind === 0) typeText(plane.callsign);
  const [a, b] = kind === 1 ? [Math.round(plane.feet / 25) * 25, 0] : [Math.round(plane.east), plane.north];
  if (!model.ui_sky_compose(kind, plane.icao, a, b)) return;
  const snr = model.ui_sky_snr(plane.km, radioNoise()), seed = skySeed++;
  const outcome = model.ui_sky_send(snr, seed);
  const [line, words] = textFrom(model.ui_sky_label).split("\t");
  const message = { kind, snr, seed, outcome, line, words, wrong: model.ui_sky_wrong_bits(), hex: textFrom(model.ui_sky_hex) };
  fly8bits(plane, message, () => arrive(plane, message));
}

/** What the tower does with it. */
function arrive(plane, message) {
  if (!planes.includes(plane)) return; // the sky was started again meanwhile
  const { outcome, line, words } = message;
  plane.last = message;
  if (outcome >= 2) {
    plane.known[line] = line === "altitude" ? thousands(parseInt(words)) + " ft" : words;
    plane.misses = 0;
    plane.wasHeard = true;
  } else plane.misses++;
  plane.lost = plane.misses >= 2;
  lean(outcome);
  drawTag(plane);
  addToLog(plane, message);
  if (plane === active) drawPass();
  missionEvent("sky", { plane, ...message });
}

function describe({ kind, outcome, wrong, line, words }) {
  if (line === "altitude") words = thousands(parseInt(words)) + " ft";
  const says = line === "other" ? words : `${line} ${words}`;
  if (outcome === 0) return "Nothing heard. The start of the message was lost in the noise.";
  if (outcome === 1) return `Thrown away. ${wrong} of 112 bits arrived wrong and the check caught it. ` +
    (line === KINDS[kind] ? `Unchecked, it would have read “${says}”.` : "Unchecked, it would have made no sense.");
  if (outcome === 3) return `The tower was fooled: ${wrong} bits are wrong and the check still passed.`;
  return `Heard: ${says}. All 112 bits are right.`;
}

// ---------- drawing ----------

const planeArt = paint => `<svg viewBox="0 0 150 62" aria-hidden="true">
  <path d="M8 6l16-2 14 22-20 4z" fill="${paint}"/>
  <path d="M10 28C44 16 112 16 136 27c8 4 8 9 0 12C104 48 40 44 10 32z" fill="#fff"/>
  <path d="M12 33c40 6 90 7 130 1-2 3-4 4-6 5C104 48 40 44 10 32z" fill="${paint}"/>
  <path d="M60 36h34L66 58H54z" fill="#d5dfe0"/><path d="M62 38h26l-7 6H60z" fill="#aebfc1"/>
  <path d="M122 25l12 4h-14z" fill="#0b3139"/>
  <g fill="#0b3139"><circle cx="52" cy="28" r="2.6"/><circle cx="64" cy="27" r="2.6"/><circle cx="76" cy="27" r="2.6"/><circle cx="88" cy="27" r="2.6"/><circle cx="100" cy="27" r="2.6"/></g>
  <path d="M141 30h5" stroke="#0b3139" stroke-width="5" stroke-linecap="round"/><ellipse cx="146" cy="30" rx="2.4" ry="17" fill="#fff" opacity=".85"/></svg>`;

const across = km => 15 + (km - KM.min) / (KM.max - KM.min) * 74;               // percent
const down = feet => 66 - (feet - FEET.min) / (FEET.max - FEET.min) * 58;

function place(plane) {
  plane.node.style.left = across(plane.km) + "%";
  plane.node.style.top = down(plane.feet) + "%";
  plane.node.firstElementChild.style.transform = plane.east < 0 ? "scaleX(-1)" : "";
}

function drawTag(plane) {
  const { callsign = "?", altitude = "height ?" } = plane.known;
  const state = plane.lost ? "lost" : plane.last?.outcome === 1 ? "bad" : plane.last ? "ok" : "";
  plane.node.className = `plane ${state} ${plane === active ? "active" : ""}`;
  plane.tag.replaceChildren(cell("b", callsign), cell("span", plane.lost ? (plane.wasHeard ? "lost" : "too faint") : altitude));
  plane.node.setAttribute("aria-label", `Aircraft ${callsign === "?" ? "not heard yet" : callsign}, ` +
    `${Math.round(plane.km)} km away${plane.lost ? ", lost" : ""}. Arrow keys move it.`);
  plane.node.setAttribute("aria-pressed", plane === active);
}

function drawPass() {
  const { known, last } = active;
  $("pass-title").textContent = known.callsign ?? "Unknown aircraft";
  $("heard").className = "passfields" + (active.lost ? " stale" : "");
  $("heard").replaceChildren(...[["Height", known.altitude], ["Speed", known.speed],
    ["Contact", active.lost ? (active.wasHeard ? "lost" : "none yet") : last ? "good" : "waiting"]].map(([name, value]) => {
    const box = cell("div");
    box.append(cell("dt", name), cell("dd", value ?? "?"));
    return box;
  }));
  $("last-event").textContent = last ? describe(last) : "Waiting for its first message.";
  $("take-apart").disabled = !last;
}

function drawControls() {
  if (document.activeElement !== $("callsign")) $("callsign").value = active.callsign;
  $("distance").value = active.km;
  $("height").value = active.feet;
  $("distance-value").textContent = `${Math.round(active.km)} km`;
  $("height-value").textContent = `${thousands(Math.round(active.feet / 25) * 25)} ft`;
  const snr = model.ui_sky_snr(active.km, radioNoise());
  const table = recorded(), near = table[Math.min(Math.max(Math.round(snr), 0), table.length - 1)];
  $("strength").textContent = `Its signal is ${snr.toFixed(1)} dB over the noise. In the recorded test at ${near.snr} dB, ` +
    `${(100 * near.received / near.trials).toFixed(0)} of 100 messages arrived.`;
  const level = radioNoise();
  $("static-value").textContent = level === 0 ? "calm" : `${level} dB more`;
  $("static").style.opacity = level / 14;
}

function addToLog(plane, message) {
  const row = cell("li", "", ["none", "bad", "ok", "bad"][message.outcome]);
  row.append(cell("b", plane.callsign), cell("span", `sent its ${KINDS[message.kind]}. ${describe(message)}`));
  $("log").prepend(row);
  while ($("log").children.length > 12) $("log").lastChild.remove();
}

/** Eight of the real bits travel to the aerial. A message nobody hears fades on the way. */
function fly8bits(plane, message, done) {
  if (stillness.matches) return done();
  const sky = $("sky").getBoundingClientRect(), from = plane.node.getBoundingClientRect(), to = $("aerial").getBoundingClientRect();
  const bits = parseInt(message.hex.slice(8, 10), 16).toString(2).padStart(8, "0");
  const node = cell("i", bits, ["none", "bad", "ok", "bad"][message.outcome]);
  $("pulses").append(node);
  const x0 = from.left - sky.left + 10, y0 = from.top - sky.top + 24, x1 = to.left - sky.left + to.width * 0.75, y1 = to.top - sky.top + 40;
  const at = (x, y) => `translate(${x}px, ${y}px)`;
  const half = at((x0 + x1) / 2, (y0 + y1) / 2);
  const path = message.outcome === 0 ? [{ transform: at(x0, y0), opacity: 1 }, { transform: half, opacity: 0 }]
    : [{ transform: at(x0, y0), opacity: 1 }, { transform: at(x1, y1), opacity: 1 }];
  if (message.outcome === 1) path.push({ transform: at(x1 + 14, sky.height - 30) + " rotate(50deg)", opacity: 0 });
  node.animate(path, { duration: 560, easing: "linear" }).finished.then(() => { node.remove(); done(); }, () => node.remove());
}

function lean(outcome) {
  if (stillness.matches || outcome === 0) return;
  $("aerial-lean").animate([{ transform: "rotate(0)" }, { transform: `rotate(${outcome === 1 ? -5 : 8}deg)` }, { transform: "rotate(0)" }],
    { duration: 420, easing: "ease-out" });
}

// ---------- moving ----------

function choose(plane) {
  const before = active;
  active = plane;
  if (before && planes.includes(before)) drawTag(before);
  drawTag(plane);
  drawControls();
  drawPass();
}

function moveTo(plane, km, feet) {
  km = Math.min(Math.max(km, KM.min), KM.max);
  feet = Math.min(Math.max(feet, FEET.min), FEET.max);
  if (Math.abs(km - plane.km) > 0.01) plane.moved = true;
  if (Math.abs(feet - plane.feet) >= 25) { plane.heightChanged = true; plane.nextKind = 1; } // say so at once
  plane.km = km;
  plane.feet = feet;
  place(plane);
  drawControls();
}

function connectPlane(plane) {
  let grab = null;
  plane.node.addEventListener("pointerdown", event => {
    const box = plane.node.getBoundingClientRect();
    grab = { x: event.clientX - box.left - box.width / 2, y: event.clientY - box.top };
    plane.node.setPointerCapture(event.pointerId);
    choose(plane);
  });
  plane.node.addEventListener("pointermove", event => {
    if (!grab) return;
    const sky = $("sky").getBoundingClientRect();
    const x = (event.clientX - grab.x - sky.left) / sky.width * 100, y = (event.clientY - grab.y - sky.top) / sky.height * 100;
    moveTo(plane, KM.min + (x - 15) / 74 * (KM.max - KM.min), FEET.min + (66 - y) / 58 * (FEET.max - FEET.min));
  });
  for (const end of ["pointerup", "pointercancel"]) plane.node.addEventListener(end, () => grab = null);
  plane.held = () => grab !== null;
  plane.node.addEventListener("click", () => choose(plane));
  plane.node.addEventListener("keydown", event => {
    const step = { ArrowLeft: [-5, 0], ArrowRight: [5, 0], ArrowUp: [0, 1000], ArrowDown: [0, -1000] }[event.key];
    if (!step) return;
    event.preventDefault();
    choose(plane);
    moveTo(plane, plane.km + step[0], plane.feet + step[1]);
  });
}

function newSky() {
  $("planes").replaceChildren();
  planes = START.map(values => {
    const plane = { ...values, known: {}, misses: 0, nextKind: 0 };
    plane.node = cell("button", "", "plane");
    plane.node.type = "button";
    plane.node.innerHTML = planeArt(plane.paint);
    plane.node.append(plane.tag = cell("span", "", "tag"));
    $("planes").append(plane.node);
    connectPlane(plane);
    place(plane);
    drawTag(plane);
    return plane;
  });
  choose(planes[0]);
}

function setFlying(on) {
  flying = on;
  $("fly").textContent = on ? "Hold the planes still" : "Let the planes fly";
}

/** Runs about 60 times a second, but only while the sky is on screen. */
function frame(now) {
  requestAnimationFrame(frame);
  const seconds = Math.min((now - lastFrame) / 1000, 0.1);
  lastFrame = now;
  if ($("sky-page").hidden) return;
  if (flying) {
    for (const plane of planes) {
      if (plane.held()) continue;
      plane.km += plane.east * 1.852 / 3600 * SKY_SPEED * seconds; // knots to km a second
      if (plane.km > KM.max || plane.km < KM.min + 10) plane.east = Math.abs(plane.east) * (plane.km > KM.max ? -1 : 1);
      place(plane);
    }
    if (!$("rename").contains(document.activeElement)) drawControls();
  }
  sinceTick += seconds * 1000;
  if (sinceTick < TICK) return;
  sinceTick = 0;
  // The chosen aircraft talks every second turn, so its label keeps up with your hand.
  const others = planes.filter(plane => plane !== active);
  transmit(turn++ % 2 === 0 ? active : others[(turn >> 1) % others.length]);
}

function connectSky() {
  for (const km of [50, 100, 150, 200, 250]) {
    const post = cell("span", `${km} km`);
    post.style.left = across(km) + "%";
    $("posts").append(post);
  }
  newSky();
  setFlying(!stillness.matches);
  $("fly").addEventListener("click", () => setFlying(!flying));
  $("static-level").addEventListener("input", drawControls);
  $("distance").addEventListener("input", () => moveTo(active, Number($("distance").value), active.feet));
  $("height").addEventListener("input", () => moveTo(active, active.km, Number($("height").value)));
  $("rename").addEventListener("submit", event => {
    event.preventDefault();
    const wanted = $("callsign").value.trim().toUpperCase();
    typeText(wanted);
    const ok = wanted !== "" && Boolean(model.ui_sky_compose(0, active.icao, 0, 0));
    $("callsign-error").textContent = ok ? "" : "ADS-B has room for 1 to 8 characters: letters A to Z, digits and spaces.";
    if (!ok) return;
    active.callsign = wanted;
    active.renamed = true;
    transmit(active, 0);
  });
  $("take-apart").addEventListener("click", () => takeApart(active.callsign, active.last));
  requestAnimationFrame(now => { lastFrame = now; requestAnimationFrame(frame); });
}
