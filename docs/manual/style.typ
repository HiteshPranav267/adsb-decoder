// Design of the manual: a 128 x 235 mm airline timetable. Chapters open as boarding passes,
// the page number is a luggage tag, notes are ticket stubs.
#let night = rgb("#0b3139")
#let teal = rgb("#17535f")
#let coral = rgb("#e2583e")
#let brick = rgb("#b93a22")
#let sun = rgb("#f6b73c")
#let wine = rgb("#8f3f4f")
#let mist = rgb("#e4eef0")
#let soft = rgb("#45626a")
#let rule = rgb("#c3ced0")

#let head(body, size: 10pt, fill: night, weight: 700) = text(font: "Jost", weight: weight, size: size, fill: fill, body)
#let typed(body, size: 9pt, fill: night) = text(font: "Courier Prime", weight: 700, size: size, fill: fill, body)
#let mono(body) = text(font: "Inconsolatazi4", size: 1.04em, body)

// The number of a chapter as eight bits of pulse position modulation, like a barcode.
// Each bit has one pulse: first half for 1, second half for 0.
#let pulses(number, width: 30mm, height: 9mm, fill: night) = box(width: width, height: height, {
  let chip = width / 16
  for i in range(8) {
    let bit = calc.rem(calc.quo(number, calc.pow(2, 7 - i)), 2)
    place(dx: chip * (2 * i + 1 - bit), rect(width: chip, height: height, fill: fill))
  }
  place(bottom, line(length: width, stroke: 0.6pt + fill))
})

#let little-plane(size: 9mm, body: white, paint: coral) = box(width: size, height: size * 0.42, {
  let u = size / 100
  place(polygon(fill: paint, (4 * u, 0 * u), (15 * u, 0 * u), (25 * u, 17 * u), (10 * u, 20 * u)))
  place(dx: 6 * u, dy: 13 * u, ellipse(width: 90 * u, height: 17 * u, fill: body))
  place(polygon(fill: paint, (42 * u, 23 * u), (62 * u, 23 * u), (46 * u, 42 * u), (37 * u, 42 * u)))
})

#let bands = (rgb("#f9c85d"), rgb("#f39a4a"), rgb("#e2694a"), rgb("#a3505a"), rgb("#2c5f6e"), night)

/// The opening of a chapter. `leaving` and `arriving` are what the reader has before and after.
#let chapter(title, leaving, arriving, short: none) = {
  pagebreak(weak: true)
  // The heading itself is invisible here. It feeds the contents, the bookmarks and the footer.
  place(hide(heading(level: 1, title)))
  context {
    let n = counter(heading).get().first()
    let last = 10
    place(top + left, dx: -14mm, dy: -15mm, box(width: 128mm, height: 63mm, clip: true, {
      for i in range(9) {
        let x = -30mm + 22mm * i + 1.3mm * (n - 5)
        place(polygon(fill: bands.at(calc.rem(i + n + 4, 6)), (x + 14mm, 0mm), (x + 37mm, 0mm), (x + 23mm, 80mm), (x, 80mm)))
      }
      // The route: the little plane moves on with every chapter.
      place(dx: 14mm, dy: 9.5mm, line(length: 100mm, stroke: (paint: white, thickness: 1pt, dash: "dashed")))
      place(dx: 13mm + 91mm * (n - 1) / (last - 1), dy: 6mm, little-plane(size: 10mm, paint: night))
      // The pass
      place(dx: 14mm, dy: 18mm, box(width: 100mm, height: 38mm, fill: white, radius: 1.6mm, clip: true, {
        place(box(width: 72mm, height: 38mm, inset: (x: 5mm, y: 4mm), {
          set par(justify: false)
          text(font: "Yellowtail", size: 27pt, fill: brick, title)
          v(1fr)
          grid(columns: (1fr, 1fr), column-gutter: 4mm,
            [#head("From", size: 8pt, fill: soft, weight: 400) \ #typed(leaving, size: 8.6pt)],
            [#head("To", size: 8pt, fill: soft, weight: 400) \ #typed(arriving, size: 8.6pt)])
        }))
        place(dx: 72mm, line(angle: 90deg, length: 38mm, stroke: (paint: night, thickness: 1.2pt, dash: "dashed")))
        place(dx: 72mm, box(width: 28mm, height: 38mm, inset: (x: 4mm, y: 3.5mm), align(center, {
          head("Gate", size: 9pt, fill: soft, weight: 400)
          v(1.5mm)
          head(str(n), size: 40pt, weight: 900)
          v(1fr)
          pulses(n, width: 20mm, height: 6mm)
        })))
      }))
    }))
  }
  v(53mm)
}

/// The luggage tag with the page number.
#let luggage(number, right-side) = box(width: 15mm, height: 7mm, {
  let w = 15mm
  let points = ((0mm, 1.7mm), (2mm, 0mm), (w, 0mm), (w, 7mm), (2mm, 7mm), (0mm, 5.3mm))
  let shape = if right-side { points } else { points.map(((x, y)) => (w - x, y)) }
  place(polygon(fill: sun, ..shape))
  let hole = if right-side { 1.5mm } else { w - 3.3mm }
  place(dx: hole, dy: 2.6mm, circle(radius: 0.9mm, fill: white))
  // the string
  let (a, b) = if right-side { (2.4mm, -7mm) } else { (w - 2.4mm, w + 7mm) }
  place(curve(stroke: 0.7pt + night, curve.move((a, 3.5mm)), curve.cubic(((a + b) / 2, 0mm), ((a + b) / 2, 7mm), (b, 3mm))))
  place(dx: if right-side { 3.6mm } else { 0mm }, box(width: w - 3.6mm, height: 7mm, align(center + horizon, head(number, size: 10pt, weight: 900))))
})

#let footer = context {
  let page-number = counter(page).display()
  let odd = calc.odd(here().page())
  let past = query(selector(heading.where(level: 1)).before(here()))
  let title = if past.len() > 0 { past.last().body } else { [] }
  let words = link(<contents>, head(title, size: 8.5pt, fill: teal, weight: 400))
  if odd { grid(columns: (1fr, auto), column-gutter: 9mm, align: (right + horizon, right), words, luggage(page-number, true)) }
  else { grid(columns: (auto, 1fr), column-gutter: 9mm, align: (left, left + horizon), luggage(page-number, false), words) }
}

/// A note, as a ticket stub.
#let stub(title, body) = block(width: 100%, breakable: false, above: 11pt, below: 11pt, fill: rgb("#fde3b0"), radius: 1.2mm, clip: true,
  grid(columns: (23mm, 1fr), stroke: (x, y) => if x == 1 { (left: (paint: white, thickness: 2pt, dash: "dotted")) },
    grid.cell(fill: sun, inset: 6pt, align: center + horizon, { set par(justify: false); set text(hyphenate: false); head(title, size: 9.5pt) }),
    grid.cell(inset: (x: 8pt, y: 7pt), text(size: 8.6pt, body))))

/// Something to type.
#let cmd(body) = block(width: 100%, breakable: false, above: 8pt, below: 9pt, fill: night, radius: 1mm, inset: (x: 8pt, y: 7pt), {
  show raw: set text(font: "Courier Prime", size: 7pt, fill: white)
  set par(leading: 5pt)
  body
})
/// What the computer answers.
#let out(body) = block(width: 100%, breakable: false, above: 8pt, below: 10pt, stroke: 0.8pt + night, radius: 1mm, inset: (x: 5pt, y: 7pt), {
  show raw: set text(font: "Courier Prime", size: 5.85pt, fill: night)
  set par(leading: 4pt)
  body
})

/// Cut lines out of a source file of the project, so the book always shows the real code.
/// `from` is a piece of the first line, `lines` how many to take.
#let excerpt(path, from, lines, lang: "rust", size: 6.7pt) = {
  let all = read("../../" + path).replace("\r", "").split("\n")
  let first = all.position(line => line.contains(from))
  let cut = all.slice(first, first + lines)
  let indent = cut.first().len() - cut.first().trim(at: start).len()
  let cut = cut.map(line => if line.len() >= indent { line.slice(indent) } else { line })
  block(width: 100%, breakable: false, above: 9pt, below: 9pt, {
    block(fill: teal, inset: (x: 7pt, y: 3.5pt), below: 0pt, radius: (top: 1mm), typed(path + ", line " + str(first + 1), size: 7pt, fill: white))
    block(width: 100%, fill: mist, inset: (x: 7pt, y: 6pt), above: 0pt, radius: (bottom: 1mm, top-right: 1mm), {
      set par(leading: 4.2pt, justify: false)
      grid(columns: (auto, 1fr), column-gutter: 7pt, row-gutter: 4.2pt,
        ..cut.enumerate().map(((i, line)) => (
          text(font: "Inconsolatazi4", size: 7pt, fill: brick, weight: 700, str(i + 1)),
          { show raw: set text(font: "Inconsolatazi4", size: size); raw(line, lang: lang) })).flatten())
    })
  })
}
/// The explanation next to it: (line, words) pairs.
#let by-line(..pairs) = block(above: 7pt, below: 10pt, breakable: false, grid(columns: (4mm, 1fr), column-gutter: 5pt, row-gutter: 5pt,
  ..pairs.pos().map(((n, words)) => (align(right, text(font: "Inconsolatazi4", size: 8.6pt, weight: 700, fill: brick, n)), text(size: 8.8pt, words))).flatten()))

// ---- pictures of the page, with numbered marks measured by screenshots.py
#let marks = json("figures/marks.json")
#let badge(n) = box(baseline: 1mm, circle(radius: 2.1mm, fill: sun, stroke: 0.9pt + night, inset: 0pt, align(center + horizon, head(str(n), size: 7.6pt, weight: 900))))
#let shot(name, width: 100%, caption, ..notes) = {
  block(breakable: false, above: 9pt, below: 7pt, figure(caption: caption, layout(size => {
    let w = size.width * width
    let picture = image("figures/" + name + ".png", width: w)
    let h = measure(picture).height
    box(width: w, height: h, {
      place(box(radius: 1mm, clip: true, picture))
      for (i, (x, y)) in marks.at(name).enumerate() { place(dx: x * w - 2.1mm, dy: y * h - 2.1mm, badge(i + 1)) }
    })
  })))
  grid(columns: (6mm, 1fr), row-gutter: 5.5pt,
    ..notes.pos().enumerate().map(((i, words)) => (badge(i + 1), text(size: 8.8pt, words))).flatten())
  v(4pt)
}

#let data-table(columns: auto, align: left, ..cells) = block(above: 9pt, below: 11pt, {
  set text(size: 8.2pt)
  set par(justify: false)
  table(columns: columns, align: align, inset: (x: 4pt, y: 4.2pt), stroke: (x, y) => (bottom: if y == 0 { 1.4pt + night } else { 0.5pt + rule }), ..cells)
})
#let th(body) = head(body, size: 8.6pt)

#let book(body) = {
  set document(title: "Say again? The ADS-B decoder", author: "Hitesh Pranav Reddy", keywords: ("ADS-B", "Rust", "SystemVerilog", "CRC"))
  set text(font: "TeX Gyre Schola", size: 9.2pt, fill: rgb("#14272c"), lang: "en", region: "GB")
  set par(justify: true, leading: 5.6pt, spacing: 8pt)
  set heading(numbering: "1.1")
  show "C++": box("C\u{2060}++")
  show heading.where(level: 2): it => block(above: 15pt, below: 7pt, sticky: true, head(it.body, size: 14pt, fill: teal, weight: 900))
  show heading.where(level: 3): it => block(above: 11pt, below: 5pt, sticky: true, head(it.body, size: 10.5pt, fill: brick))
  show figure.caption: it => align(left, text(size: 8.2pt, fill: soft, it.body))
  set figure(gap: 5pt)
  show raw.where(block: false): set text(font: "Inconsolatazi4", size: 1.3em)
  show link: it => if type(it.dest) == str { text(fill: brick, it) } else { it }
  set list(marker: box(baseline: -1.2pt, polygon(fill: coral, (0pt, 0pt), (5pt, 2.5pt), (0pt, 5pt))), indent: 0pt, body-indent: 6pt, spacing: 6pt)
  set enum(numbering: n => head(str(n), size: 9.5pt, fill: brick, weight: 900), body-indent: 6pt, spacing: 6pt)
  body
}
