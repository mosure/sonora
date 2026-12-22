#!/usr/bin/env python3
"""Engrave the exported MusicXML as a printable, linked vector score.

Run `cargo run --example songbook` first. Requires Inkscape on PATH and
verovio, reportlab and pypdf in the Python environment.
"""

from io import BytesIO
from math import sin
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory
import xml.etree.ElementTree as ET

from pypdf import PdfReader, PdfWriter, Transformation
from reportlab.lib.colors import HexColor
from reportlab.lib.pagesizes import A4
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.pdfgen.canvas import Canvas
import verovio

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "output" / "pdf" / "sonora-songbook.pdf"
W, H = A4
M = 42
INK, SUB, ACCENT, LIGHT = "#1C2027", "#53565E", "#BA4824", "#DAD5CE"
TIPS = {
    "First Light": "Let the right hand sing over quiet fifths. Give the melody room to breathe in bar 8.",
    "Paper Boats": "Count all four beats through the long notes. Add the bass gently in bar 9.",
    "A Small Orbit": "Lean into the first beat of each bar. Keep the next two beats light and even.",
    "The Old Pier": "Play the bass note with weight, then let the two answering chords float.",
    "Driftwood": "Keep the left wrist loose as the broken chords rise. Let the melody move freely above them.",
    "Night Train": "Keep a steady pulse in the left hand. Shape the repeated notes into four-bar phrases.",
    "An Ember Rises": "Bring out the highest note of each chord. Save the strongest sound for bar 21.",
    "Beyond the Sound": "Group the six eighths into three beats. Let the last two bars settle without rushing.",
}


def text(c, x, y, value, size=10, color=INK, face="Inter", align="left"):
    c.setFillColor(HexColor(color))
    c.setFont(face, size)
    {"left": c.drawString, "right": c.drawRightString, "center": c.drawCentredString}[align](x, y, value)


def rule(c, y):
    c.setLineWidth(.55)
    c.setStrokeColor(HexColor(LIGHT))
    c.line(M, y, W-M, y)


def mark(c, x, y):
    c.setFillColor(HexColor(ACCENT))
    for n, h in enumerate((10, 16, 12, 8)):
        c.roundRect(x+n*4, y+n*.9, 2.8, h, 1.2, fill=1, stroke=0)


def cover(c, titles):
    mark(c, M, H-52)
    text(c, M+22, H-51, "SONORA   /   ORIGINALS", 10)
    text(c, W-M, H-51, "SOLO PIANO     ·     VOL.  01", 9, SUB, align="right")
    text(c, M, H-123, "Piano miniatures", 50, INK, "Lora")
    text(c, M+1, H-151, "Eight pieces for two hands", 15, SUB)
    c.saveState()
    panel = c.beginPath()
    panel.roundRect(M, H-350, W-2*M, 168, 8)
    c.clipPath(panel, stroke=0)
    c.linearGradient(0, H-182, 0, H-341, [HexColor("#7F3739"), HexColor("#FFA968")])
    c.setFillColor(HexColor("#FFEDB6"))
    c.circle(W*.36, H-265, 43, fill=1, stroke=0)
    for i in range(25):
        path = c.beginPath()
        for j in range(151):
            t = j/150
            point = (M-1+t*(W-2*M+2), H-274-i*4.1+14*sin(6*t-2+i*.09)+5*sin(18*t+i*.12))
            (path.lineTo if j else path.moveTo)(*point)
        if i == 0:
            path.lineTo(W-M+1, H-352)
            path.lineTo(M-1, H-352)
            c.setFillColor(HexColor("#371F27"))
            c.drawPath(path, fill=1, stroke=0)
        else:
            c.setLineWidth(.48)
            c.setStrokeColor(HexColor("#CE8054"))
            c.drawPath(path)
    c.restoreState()
    y = H-390
    for x, label in ((M, "NO."), (M+34, "PIECE"), (M+273, "LEVEL"), (M+396, "BPM")):
        text(c, x, y, label, 8.5, SUB)
    text(c, W-M, y, "PAGE", 8.5, SUB, align="right")
    for i, (title, level, bpm, page) in enumerate(titles, 1):
        rule(c, y-11)
        c.linkRect(title, title, (M, y-56, W-M, y-11), relative=0, thickness=0)
        y -= 45
        text(c, M, y+6, f"{i:02}", 10, ACCENT)
        text(c, M+34, y+5, title, 15, INK, "Lora")
        text(c, M+273, y+6, level, 10, SUB)
        text(c, M+396, y+6, bpm, 10, SUB)
        text(c, W-M, y+6, str(page), 11, INK, align="right")
    rule(c, y-11)
    text(c, M, 43, "Sonora Originals", 10, SUB)
    text(c, W-M, 43, "Select a title to open the score.", 9, SUB, align="right")
    c.showPage()


def engrave(doc, tmp, index):
    # A page break every four systems keeps both hands on the same page.
    measures = doc.findall(".//measure")
    for j in range(4, len(measures), 4):
        kind = "new-page" if j == 16 and len(measures) > 24 else "new-system"
        measures[j].insert(0, ET.Element("print", {kind: "yes"}))
    doc.find(".//part-name").text = ""
    rows = 4 if len(measures) > 24 else len(measures)//4
    tool = verovio.toolkit()
    tool.setOptions(dict(
        font="Bravura", svgTextAsPaths=True, minLastJustification=0.01,
        xmlIdChecksum=True, header="none", footer="none", breaks="encoded",
        pageWidth={4: 1680, 5: 1740, 6: 1900}[rows], pageHeight=2900,
        spacingStaff=10, spacingSystem={4: 27, 5: 14, 6: 10}[rows],
        adjustPageHeight=True, pageMarginLeft=28, pageMarginRight=10,
        pageMarginTop=7, pageMarginBottom=12,
    ))
    assert tool.loadData(ET.tostring(doc.getroot(), encoding="unicode"))
    svg = "http://www.w3.org/2000/svg"
    ET.register_namespace("", svg)
    ET.register_namespace("xlink", "http://www.w3.org/1999/xlink")
    for n in range(1, tool.getPageCount()+1):
        tree = ET.fromstring(tool.renderToSVG(n))
        # Inkscape ignores Verovio's visibility rule for layout placeholders.
        for parent in tree.iter():
            for child in list(parent):
                if "placeholder" in child.get("class", "").split():
                    parent.remove(child)
        path = tmp / f"{index}-{n}.svg"
        ET.ElementTree(tree).write(path, encoding="utf-8")
        run(["inkscape", str(path), "--export-type=pdf", "--export-text-to-path"], check=True)
        yield PdfReader(path.with_suffix(".pdf")).pages[0]


def make():
    for font in ("Lora", "Inter"):
        pdfmetrics.registerFont(TTFont(font, str(ROOT/"assets"/"fonts"/(font+".ttf"))))
    with TemporaryDirectory() as tmp:
        titles = []
        sheets = []
        for idx, path in enumerate(sorted((ROOT/"scores").glob("*.musicxml")), 1):
            doc = ET.parse(path)
            title = doc.findtext(".//work-title")
            tags = {t.get("name"): t.text for t in doc.iter("miscellaneous-field")}
            bpm = doc.findtext(".//per-minute")
            pages = list(engrave(doc, Path(tmp), idx))
            titles.append((title, tags["difficulty"], bpm, len(sheets)+2))
            for n, page in enumerate(pages, 1):
                sheets.append((idx, title, tags, n, len(pages), page))

        data = BytesIO()
        c = Canvas(data, pagesize=A4, invariant=True)
        c.bookmarkPage("index")
        c.addOutlineEntry("Piano miniatures", "index")
        cover(c, titles)
        for number, (idx, title, tags, n, count, page) in enumerate(sheets, 2):
            if n == 1:
                c.bookmarkPage(title)
                c.addOutlineEntry(title, title)
            mark(c, M, H-43)
            text(c, M+22, H-41, f"SONORA    /    {idx:02}", 9, ACCENT)
            text(c, W-M, H-41, f'{tags["style"]}     /     {tags["difficulty"]}', 10, SUB, align="right")
            text(c, M, H-80, title, 28, INK, "Lora")
            if count > 1:
                text(c, W-M, H-77, f"{n}  /  {count}", 11, SUB, align="right")
            text(c, M, H-100, TIPS[title], 9.5, SUB)
            rule(c, H-113)
            rule(c, 50)
            text(c, M, 29, "Sonora Originals     /     Piano miniatures", 8.5, SUB)
            c.linkRect("Contents", "index", (M, 15, M+190, 45), relative=0, thickness=0)
            text(c, W-M, 29, f"{number:02}", 10, INK, align="right")
            c.showPage()
        c.save()
        writer = PdfWriter(clone_from=PdfReader(data))
        for target, (*_, source) in zip(list(writer.pages)[1:], sheets, strict=True):
            w, h = float(source.mediabox.width), float(source.mediabox.height)
            scale = min((W-2*M)/w, (H-198)/h)
            dx, dy = (W-w*scale)/2, H-131-h*scale
            target.merge_transformed_page(source, Transformation().scale(scale).translate(dx, dy))
        writer.metadata = {"/Title": "Piano miniatures", "/Author": "Sonora Originals", "/Subject": "Eight original scores for solo piano", "/Creator": "Sonora"}
        OUT.parent.mkdir(parents=True, exist_ok=True)
        writer.write(OUT)
        print(f"{OUT}    {len(writer.pages)} pages")


if __name__ == "__main__":
    make()
