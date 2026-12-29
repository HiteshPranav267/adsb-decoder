// The missions at the top, and the explanations of technical words.

const MISSIONS = [
  { page: "sky", title: "Lose a plane",
    task: "Drag RUST1 to the right, away from the aerial, until the tower loses it.",
    test: (type, e) => type === "sky" && e.plane.moved && e.plane.wasHeard && e.plane.lost,
    done: "Lost. Its signal gets weaker with distance, but the noise stays just as strong. Out here the tower reads some bits wrong, or misses the message completely." },
  { page: "sky", title: "Bring it back, at a new height",
    task: "Drag it close to the aerial again, and higher or lower than before. Wait for the tower to read the new height.",
    test: (type, e) => type === "sky" && e.plane.heightChanged && e.outcome === 2 && e.line === "altitude"
      && parseInt(e.words) === Math.round(e.plane.feet / 25) * 25,
    done: "The tower cannot see where you put it. The height travelled as 12 bits inside a message, and the receiver read it back." },
  { page: "sky", title: "Send your own name",
    task: "Type a callsign of up to 8 letters and digits in the box under the sky, then press Send.",
    test: (type, e) => type === "sky" && e.plane.renamed && e.outcome === 2 && e.line === "callsign" && e.words === e.plane.callsign,
    done: "That was your text as radio pulses, six bits for each letter, buried in noise and read back." },
  { page: "message", title: "Break one bit",
    task: "Under the sky, press “Take its last message apart”. Then tap any single bit to flip it.",
    test: (type, e) => type === "bits" && e.flips === 1 && !e.passes,
    done: "Caught. The last 24 bits of every message are a check on the rest. Any one or two wrong bits always show up." },
  { page: "message", title: "Fool the check",
    task: "Now press “Damage it in a way the CRC misses”.",
    test: (type, e) => type === "bits" && e.flips > 1 && e.passes,
    done: "Wrong bits, and the check passes. The damage has the same shape as the number the check divides by. Noise almost never does this by chance." },
  { page: "range", title: "Find the edge",
    task: "Find a signal strength where some of the 100 messages arrive, but not all of them.",
    test: (type, e) => type === "trials" && e.received >= 5 && e.received <= 95,
    done: "That is the edge of this receiver. A few dB more and everything arrives. A few less and nothing does." },
];

let mission = 0, missionDone = false;

function drawMission() {
  const over = mission >= MISSIONS.length;
  const now = MISSIONS[mission];
  $("plan").classList.toggle("done", missionDone || over);
  $("plan-number").textContent = over ? "✓" : mission + 1;
  $("plan-of").textContent = over ? "" : `of ${MISSIONS.length}`;
  $("plan-title").textContent = over ? "That was the whole receiver" : (missionDone ? "Done: " : "") + now.title;
  $("plan-task").textContent = over ? "The other tabs show how it works inside. “The check” is a good next stop: the first example fits on paper."
    : missionDone ? now.done : now.task;
  $("plan-next").hidden = !missionDone && !over;
  $("plan-next").textContent = over ? "Start again" : "Next";
  $("plan-skip").hidden = missionDone || over;
  const elsewhere = !over && !missionDone && now.page !== currentPage;
  // Mission 4 starts in the sky, because that is where the button is.
  $("plan-go").hidden = !elsewhere || (mission === 3 && currentPage === "sky");
  if (elsewhere) $("plan-go").textContent = `Go to “${$("tab-" + now.page).textContent}”`;
}

function setMission(number) {
  mission = number;
  missionDone = false;
  $("plan-toast").hidden = true;
  for (const plane of planes) plane.moved = plane.heightChanged = plane.renamed = false;
  drawMission();
}

function missionEvent(type, data) {
  if (missionDone || mission >= MISSIONS.length || !MISSIONS[mission].test(type, data)) return;
  missionDone = true;
  drawMission();
  // On a small screen the mission card may be out of sight.
  $("plan-toast").hidden = $("plan").hidden || $("plan").getBoundingClientRect().bottom > 60;
}

const WORDS = {
  callsign: ["Callsign", "The name an aircraft uses on the radio, up to 8 letters and digits. Each character is sent as 6 bits."],
  pulse: ["Pulse", "A short burst of radio, half a microsecond long. Every bit contains exactly one, so the receiver only has to decide whether it came early or late."],
  snr: ["Signal over noise (SNR)", "How much stronger a pulse is than the background noise, in decibels (dB). 3 dB more means twice the power, 10 dB more means ten times."],
  preamble: ["Preamble", "Four pulses with fixed gaps, sent before every message. They tell the receiver “a message starts exactly here”."],
  sample: ["Sample", "One measurement of the signal strength, a number from 0 to 255. The receiver takes 8 million of them a second, 8 for each bit."],
  register: ["Register", "A small memory inside a circuit that holds one number until the next tick of the clock."],
  crc: ["CRC", "Cyclic redundancy check. The sender divides the message by a fixed number and adds the remainder at the end. The receiver divides again, and an undamaged message leaves 0."],
  xor: ["XOR", "Compare two bits: the result is 1 if they differ and 0 if they are the same. It works like subtracting without ever borrowing, so it is very cheap in hardware."],
  hex: ["Hex digits", "Counting in sixteens: 0 to 9, then A to F. One hex digit stands for 4 bits, so 112 bits fit in 28 digits."],
};

let noteFrom = null; // the word that was tapped, so focus can go back to it

function closeNote() {
  if ($("note").hidden) return;
  $("note").hidden = true;
  noteFrom?.focus();
}

function connectGuide() {
  $("plan-next").addEventListener("click", () => {
    setMission(mission >= MISSIONS.length ? 0 : mission + 1);
    if (mission < 3) showPage("sky"); // later missions offer a button instead
  });
  $("plan-skip").addEventListener("click", () => setMission(mission + 1));
  $("plan-go").addEventListener("click", () => showPage(MISSIONS[mission].page));
  $("plan-toast").addEventListener("click", () => {
    $("plan-toast").hidden = true;
    scrollTo(0, 0);
    $("plan-next").focus();
  });
  $("plan-hide").addEventListener("click", () => { $("plan").hidden = true; $("plan-show").hidden = false; });
  $("plan-show").addEventListener("click", () => {
    $("plan").hidden = false;
    $("plan-show").hidden = true;
    scrollTo(0, 0);
  });
  document.addEventListener("click", event => {
    const word = event.target.closest(".term");
    if (word) {
      event.preventDefault(); // some words sit inside a label
      noteFrom = word;
      [$("note-title").textContent, $("note-text").textContent] = WORDS[word.dataset.term];
      $("note").hidden = false;
      $("note-close").focus();
    } else if (!event.target.closest("#note")) $("note").hidden = true;
  });
  $("note-close").addEventListener("click", closeNote);
  document.addEventListener("keydown", event => { if (event.key === "Escape") closeNote(); });
  setMission(0);
}
