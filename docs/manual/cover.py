"""Draws the front and back cover of the manual as SVG:  python docs/manual/cover.py

The ones and zeros the plane shouts are a real message, 8D4840D6202CC371C32CE0576098,
in the right order. The four the lightning hits are the only wrong ones.
"""

import math
from pathlib import Path

HERE = Path(__file__).parent
W, H = 1280, 2350
NIGHT, TEAL, CORAL, SUN, WINE, INK = "#0b3139", "#17535f", "#e2583e", "#f6b73c", "#8f3f4f", "#072a31"
MESSAGE = f"{0x8D4840D6202CC371C32CE0576098:0112b}"


def rays(cx, cy, colours, start, end):
    """Flat wedges of dusk, like a travel poster."""
    out, step = "", (end - start) / len(colours)
    for i, colour in enumerate(colours):
        a, b = (math.radians(start + step * (i + d)) for d in (0, 1.02))
        r = 4000
        out += f'<path fill="{colour}" d="M{cx} {cy}L{cx + r * math.cos(a):.0f} {cy - r * math.sin(a):.0f}L{cx + r * math.cos(b):.0f} {cy - r * math.sin(b):.0f}z"/>'
    return out


def cloud(x, y, s, colour):
    return (f'<path transform="translate({x} {y}) scale({s})" fill="{colour}" d="M0 90C-50 90-60 30-8 22-10-34 66-52 96-10 '
            f'124-62 214-54 222 8 268-18 326 12 312 56 340 60 340 90 312 90z"/>')


def bolt(x, y, s, turn=0):
    return f'<path transform="translate({x} {y}) rotate({turn}) scale({s})" fill="{SUN}" d="M40 0L0 92h34L12 176 92 66H54L84 0z"/>'


def plane(x, y, s, turn, mouth=True):
    """A propeller airliner facing left. Its nose is a face."""
    face = ('<path d="M-318 24C-300-4-262-6-250 12-258 60-300 64-318 24z" fill="#5b1420"/><path d="M-306 40q22-16 46-4-12 18-28 18-12 0-18-14z" fill="#e2583e"/>'
            if mouth else '<path d="M-318 22q22 26 58 14" fill="none" stroke="#072a31" stroke-width="7" stroke-linecap="round"/>')
    windows = "".join(f'<rect x="{wx}" y="-34" width="22" height="28" rx="9" fill="{NIGHT}"/>' for wx in range(-150, 190, 48))
    return f'''<g transform="translate({x} {y}) rotate({turn}) scale({s})">
  <path d="M250-20L372-150h52L356 0z" fill="{CORAL}"/><path d="M262 6l120-34h40L330 30z" fill="#c8412a"/>
  <path d="M-338 2C-320-66-220-80-60-80 140-80 300-46 372-8 300 34 130 72-80 72-230 72-330 52-338 2z" fill="#fff"/>
  <path d="M-334 20C-316 56-220 72-80 72 130 72 300 34 372-8 250 14 80 34-120 34-230 34-300 26-334 20z" fill="{CORAL}"/>
  <path d="M-262-72q36-8 78-8l-8 34h-74z" fill="{NIGHT}"/><circle cx="-232" cy="-56" r="9" fill="#fff"/>
  {windows}{face}
  <path d="M-60 22L120 22 236 190h-54z" fill="#dbe5e6"/><path d="M-60 22h180l30 44H-20z" fill="#aebfc1"/>
  <g fill="{TEAL}"><path d="M-50 52h96q18 18 0 36h-96q-22-18 0-36z"/><path d="M32 106h84q18 16 0 32H32q-20-16 0-32z"/></g>
  <ellipse cx="-72" cy="70" rx="7" ry="62" fill="#fff" opacity=".9"/><ellipse cx="14" cy="122" rx="6" ry="52" fill="#fff" opacity=".9"/>
</g>'''


def shouting(mx, my, wrong):
    """The 112 bits in eight rays, growing as they leave the mouth."""
    out, order = "", 0
    for ring in range(14):
        r = 205 + 38 * ring + ring * ring * 1.3
        for ray in range(8):
            a = math.radians(214 + ray * 6.8)
            x, y = mx + r * math.cos(a), my - r * math.sin(a)
            size = 25 + ring * 3.1
            colour, turn = "#fff", -(math.degrees(a) - 180) * 0.6
            if order in wrong:
                colour, turn, x, y = SUN, turn + 50, x + 8, y + 10
            out += (f'<text x="0" y="0" transform="translate({x:.1f} {y:.1f}) rotate({turn:.1f})" font-family="Jost" font-weight="900" '
                    f'font-size="{size:.0f}" fill="{colour}" text-anchor="middle">{MESSAGE[order]}</text>')
            order += 1
    return out


def aerial(x, y, lean, listening=True):
    """A rooftop aerial. Six rods, one eye and a hand behind its ear."""
    rods = "".join(f'<path d="M{-150 + 62 * i} {-92 + 8 * i}V{92 - 8 * i}"/>' for i in range(6))
    hand = ('<path d="M-14 104C-90 96-150 54-186 0" stroke="#fff" stroke-width="15" fill="none" stroke-linecap="round"/>'
            '<path d="M-214-52q-18 40 8 74 30 20 44-10-2-24-18-28 2-22-34-36z" fill="#fff"/>') if listening else ""
    eye = ('<circle cx="22" cy="66" r="19" fill="#fff"/><circle cx="29" cy="60" r="9" fill="#072a31"/><path d="M-22 116q24 14 48 2" stroke="#072a31" stroke-width="7" fill="none" stroke-linecap="round"/>'
           if listening else '<path d="M4 70q16-16 34 0M-46 70q14-16 30 0" stroke="#072a31" stroke-width="7" fill="none" stroke-linecap="round"/><path d="M-30 100q24 26 52 0" stroke="#072a31" stroke-width="7" fill="none" stroke-linecap="round"/>')
    return f'''<g transform="translate({x} {y})">
  <g transform="rotate({lean})"><g stroke="#fff" stroke-width="15" stroke-linecap="round" fill="none"><path d="M-180 0H200"/>{rods}</g>
  <circle cx="0" cy="84" r="62" fill="{SUN}"/>{eye}{hand}</g></g>'''


def roofs():
    lit = "".join(f'<rect x="{x}" y="{y}" width="34" height="46" fill="{SUN}"/>' for x, y in
                  ((470, 2100), (524, 2100), (806, 2170), (960, 2060), (1014, 2060), (1180, 2150), (62, 2150), (116, 2150)))
    return (f'<path fill="{TEAL}" d="M0 2350V2010l130-90 130 90v60h150v-90h240v110h100v-60h90V1960l110-70 110 70v120h220v270z"/>'
            f'<path fill="{INK}" d="M0 2350V2080h420v-50h210v90h120v-70l70-40 70 40v-20h180v80h210v240z"/>{lit}')


def cat(x, y, ears_covered=True):
    """It has heard enough."""
    paws = (f'<g stroke="{INK}" stroke-width="17" stroke-linecap="round" fill="none"><path d="M-34-64Q-74-104-40-138M34-64Q74-104 40-138"/></g>'
            if ears_covered else "")
    return f'''<g transform="translate({x} {y})" fill="{INK}"><path d="M-46 0C-58-70-30-104 0-104S58-70 46 0z"/><circle cx="0" cy="-122" r="36"/>
  <path d="M-34-134l-24-26 40 6zM34-134l24-26-40 6z"/><path d="M44-8c60 6 70-50 46-74" stroke="{INK}" stroke-width="15" fill="none" stroke-linecap="round"/>
  {paws}
  <path d="M-22-122q8 8 16 0M6-122q8 8 16 0" stroke="{SUN}" stroke-width="5" fill="none" stroke-linecap="round"/></g>'''


def svg(body):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}">{body}</svg>'


def text(x, y, size, words, colour="#fff", family="Jost", weight=700, anchor="start"):
    return f'<text x="{x}" y="{y}" font-family="{family}" font-weight="{weight}" font-size="{size}" fill="{colour}" text-anchor="{anchor}">{words}</text>'


DUSK = ["#f9c85d", "#f4a74f", "#ee8a49", "#e2694a", "#b9535a", "#8f3f4f", "#4c4d63", "#2c5f6e", TEAL, NIGHT]

front = (f'<rect width="{W}" height="{H}" fill="{NIGHT}"/>' + rays(-60, 2120, DUSK, -4, 94)
         + cloud(820, 930, 1.05, "#0f3d47") + cloud(-40, 1060, 1.0, "#0f3d47") + cloud(830, 1500, 1.0, INK)
         + bolt(960, 1035, 1.5, 4) + bolt(170, 1160, 1.5, 10) + bolt(960, 1595, 1.3, -6)
         + shouting(735, 760, {41, 58, 73, 88})
         + plane(985, 700, 1.0, -14) + roofs()
         + '<path d="M330 2090C330 1990 300 1930 372 1850" stroke="#fff" stroke-width="22" fill="none" stroke-linecap="round"/>' + aerial(420, 1764, 26)
         + cat(1100, 2072)
         + text(84, 300, 262, "Say again?", SUN, "Yellowtail", 400)
         + text(96, 462, 70, "The ADS-B decoder", weight=900)
         + text(96, 530, 46, "Hearing an aircraft through the noise", weight=400)
         + text(96, 2288, 46, "Hitesh Pranav Reddy"))

back = (f'<rect width="{W}" height="{H}" fill="{NIGHT}"/>' + rays(1340, 2120, DUSK[::-1], 86, 184)
        + plane(330, 420, 0.5, 6, mouth=False)
        + f'<g transform="translate(330 420)"><path d="M10 40V96" stroke="#fff" stroke-width="5"/><g transform="rotate(-3)"><rect x="-128" y="96" width="276" height="112" rx="10" fill="#fff"/></g>'
        + text(8, 146, 42, "KLM1023", INK, "Courier Prime", 700, "middle") + text(8, 188, 30, "read and checked", INK, "Jost", 400, "middle") + "</g>"
        + roofs()
        + '<path d="M900 2060C900 1960 900 1900 900 1800" stroke="#fff" stroke-width="22" fill="none" stroke-linecap="round"/>' + aerial(900, 1716, 0, listening=False)
        + cat(560, 2030, ears_covered=False))

for name, body in (("front", front), ("back", back)):
    (HERE / f"{name}.svg").write_text(svg(body), encoding="utf-8", newline="\n")
