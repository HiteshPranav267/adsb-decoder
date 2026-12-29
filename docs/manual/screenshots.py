"""Takes the pictures of the page for the manual, and notes where things are.

    python docs/manual/screenshots.py

Needs Playwright for Python and Microsoft Edge (part of Windows). Build the page first
(cargo run --bin build_ui). The numbered marks in the manual are placed from
figures/marks.json, which is measured from the page here, so they cannot point at the
wrong thing after the page changes.
"""

import json
from pathlib import Path

from playwright.sync_api import Page, sync_playwright

HERE = Path(__file__).parent
PAGE = (HERE.parents[1] / "ui" / "index.html").as_uri()
FIGURES = HERE / "figures"
WIDTH = 780
marks = {}


def shoot(page: Page, name: str, first: str, last: str, targets: list, pad: int = 10) -> None:
    """Save the page from element `first` to element `last`. Each target is a selector,
    with an optional place inside the element (0 to 1 across, 0 to 1 down)."""
    page.evaluate("scrollTo(0, 0)")
    top = page.locator(first).first.bounding_box()
    end = page.locator(last).first.bounding_box()
    y = max(0, top["y"] - pad)
    height = end["y"] + end["height"] + pad - y
    page.screenshot(path=FIGURES / f"{name}.png", full_page=True,
                    clip={"x": 0, "y": y, "width": WIDTH, "height": height})
    places = []
    for target in targets:
        selector, across, down = target if isinstance(target, tuple) else (target, 0, 0.5)
        box = page.locator(selector).first.bounding_box()
        places.append([round((box["x"] + across * box["width"]) / WIDTH, 4),
                       round((box["y"] + down * box["height"] - y) / height, 4)])
    marks[name] = places
    print(f"{name}: {WIDTH} x {height:.0f}, {len(places)} marks")


def run() -> None:
    FIGURES.mkdir(exist_ok=True)
    with sync_playwright() as p:
        browser = p.chromium.launch(channel="msedge")
        page = browser.new_page(viewport={"width": WIDTH, "height": 1000}, device_scale_factor=2)
        page.goto(PAGE)
        page.wait_for_timeout(5200)
        # Stop the sky while eight bits are half way to the aerial.
        page.click("#fly")
        page.wait_for_function("""() => {
            const flying = [...document.querySelectorAll('#pulses .ok')].flatMap(node => node.getAnimations());
            if (!flying.length || flying[0].currentTime < 230 || flying[0].currentTime > 400) return false;
            flying.forEach(one => one.pause());
            return true;
        }""", polling=20, timeout=60000)
        shoot(page, "sky", "#tabs", ".sky-controls", [
            ("#plan", 0.96, 0.12), ("#aerial", 0.5, 0.95), (".plane.active svg", 0.05, 0.1), (".plane.active .tag", 1.06, 0.5),
            ("#pulses .ok", -0.28, 0.5), ("#static-level", 0.6, 0.5), ("#fly", 0.5, 1.1)])
        page.click("#rename summary")
        shoot(page, "pass", ".pass", ".pass", [
            ("#heard", 0.42, 0.85), ("#last-event", 0.3, 0.8), ("#take-apart", 1.08, 0.5), ("#callsign", 0.8, 0.5), ("#distance", 0.85, 0.5)])

        page.click("#tab-message")
        page.evaluate("$('hex').value = '8D4840D6202CC371C32CE0576098'; loadReal()")
        page.locator("#message-page .bits button").nth(45).click()
        shoot(page, "message", "#message-page .page-title", "#strip", [
            ("#decision", 0.95, 0.22), ("#message-page .flipped", 3.6, 0.5), ("#message-page .sneaky", 1.07, 0.5), ("#headline", 0.35, 0.5), ("#strip .f2", 0.85, 0.35)])

        # The first noise at 6 dB that damages one to four bits.
        page.click("#tab-signal")
        page.evaluate("""() => {
            signalDb = 6;
            for (seed = 1; ; seed++) { send(); if (model.ui_locked_at() >= 0 && countFlips() > 0 && countFlips() < 5
                && [...Array(26).keys()].some(i => i > 0 && model.ui_was_flipped(i))) break; }
            $('probe').value = model.ui_locked_at() + 64 + 60; $('inside').open = true; drawWave(); drawRegisters(); scrollToStart();
        }""")
        found, flipped = page.evaluate("[model.ui_locked_at() * 3 - $('wave-box').scrollLeft, [...Array(113).keys()].find(i => i > 0 && model.ui_was_flipped(i))]")
        width = page.locator("#wave-box").bounding_box()["width"]
        at = lambda sample: (found + 3 * sample) / width
        shoot(page, "signal", "#signal-page .ticket", "#registers", [
            ("#snr", 0.75, 0.5), ("#wave-box", at(18), 0.1), ("#wave-box", at(64 + 8 * flipped - 4), 0.665),
            ("#wave-box", at(63), 0.75), ("#probe", 0.6, 0.5), ("#registers", 0.68, 0.76)])

        page.click("#tab-division")
        page.click("[value=tiny]")
        page.click("#next")
        shoot(page, "check", "#division-page .ticket", "#verdict", [
            ("label:has([value=tiny])", -0.17, 0.5), ("#next", 0.98, 0.05), ("#row-before", 1.08, 0.45), ("#row-generator", 1.08, 0.5), ("#row-after", 1.08, 0.55), ("#verdict", 0.7, 0.4)])

        page.click("#tab-range")
        page.evaluate("$('guess').value = 60; showGuess(); seed = 1")
        page.click("#run-one")
        shoot(page, "range", "#range-page .ticket", "#range-page .hint", [
            ("#odds-snr", 0.5, -0.2), ("#guess", 0.8, 0.5), ("#run-one", 0.97, 0.02), ("#odds-result", 0.35, 0.78), ("#chart-box circle", -0.9, -0.6)])

        page.click("#tab-tested")
        page.locator("#faults button").nth(4).click()
        shoot(page, "faults", "#tested-page .ticket:nth-of-type(2)", "#tested-page .ticket:nth-of-type(2)", [
            ("#faults [aria-pressed=true]", -0.05, 0.5), ("#fault-result", 0.35, 0.75)])
        # The first screen, for the README.
        page = browser.new_page(viewport={"width": 1280, "height": 890})
        page.goto(PAGE)
        page.wait_for_timeout(6000)
        page.screenshot(path=HERE.parent / "ui.png")
        browser.close()
    (FIGURES / "marks.json").write_text(json.dumps(marks, indent=1) + "\n", encoding="utf-8")


if __name__ == "__main__":
    run()
