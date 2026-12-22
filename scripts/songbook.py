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
# Systems on each page, measured in bars. Leave space for the sixteenths,
# and put the big returns and the ends of phrases at page turns.
LAYOUT = {
    "First Light": [[4,4,4,4,4], [4,4,4,4]],
    "Paper Boats": [[4,4,5,4,4]],
    "A Small Orbit": [[5,4,5,5,4,4]],
    "The Old Pier": [[5,4,5,4], [4,4,5,6]],
    "Driftwood": [[5,5,4,4,5], [4,4,5,5,5]],
    "Night Train": [[4,4,4,4], [4,4,4,4], [4,4,4,5]],
    "An Ember Rises": [[6,6,4,4,4], [4,4,4,6,4]],
    "Beyond the Sound": [[4,4,4,4,2,2], [2,2,5,6,4,4], [2,2,2,2,5,5]],
    "Where the River Turns": [
        [3,3,3,3,3,3], [3,3,2,3,3,2], [2,2,2,2,2],
        [3,3,3,3,2,2], [2,2,2,2,2], [2,2,2,3,3],
    ],
    "The Quiet Between": [[4,4,4,4,4]] * 4,
    "Postcard from June": [[5,4,4,4], [3,4,3,4,4], [3,3,4,4], [4,4,4,5]],
    "Winter Window": [[5,6,4,4,4,4]],
    "Barefoot": [[4,4,3,3], [3,3,3,3]],
    "A Letter Unsent": [[5,4,5,4], [4,3,4,5]],
    "Half a Moon": [[3,3,3,3], [3,4,3,3], [3,3,4,4]],
    "Cinders": [[3,3,4,4], [2,2,2,2], [2,2,2,2], [4,4,4,5,5]],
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
    text(c, W-M, H-51, "SOLO PIANO     /     01–16", 9, SUB, align="right")
    text(c, M, H-104, "The piano collection", 41, INK, "Lora")
    text(c, M+1, H-130, "Sixteen original pieces for two hands", 13, SUB)
    c.saveState()
    panel = c.beginPath()
    panel.roundRect(M, H-257, W-2*M, 104, 8)
    c.clipPath(panel, stroke=0)
    c.linearGradient(0, H-153, 0, H-251, [HexColor("#7F3739"), HexColor("#FFA968")])
    c.setFillColor(HexColor("#FFEDB6"))
    c.circle(W*.36, H-211, 31, fill=1, stroke=0)
    for i in range(25):
        path = c.beginPath()
        for j in range(151):
            t = j/150
            point = (M-1+t*(W-2*M+2), H-213-i*2.8+12*sin(6*t-2+i*.09)+5*sin(18*t+i*.12))
            (path.lineTo if j else path.moveTo)(*point)
        if i == 0:
            path.lineTo(W-M+1, H-262)
            path.lineTo(M-1, H-262)
            c.setFillColor(HexColor("#371F27"))
            c.drawPath(path, fill=1, stroke=0)
        else:
            c.setLineWidth(.44)
            c.setStrokeColor(HexColor("#CE8054"))
            c.drawPath(path)
    c.restoreState()
    y = H-285
    for x, label in ((0, "NO."), (31, "PIECE"), (228, "LEVEL"), (335, "KEY"), (383, "TIME"), (428, "BPM")):
        text(c, M+x, y, label, 8, SUB)
    text(c, W-M, y, "PAGE", 8, SUB, align="right")
    for i, (title, tags, meter, bpm, page) in enumerate(titles, 1):
        rule(c, y-9)
        c.linkRect(title, title, (M, y-38, W-M, y-9), relative=0, thickness=0)
        y -= 29
        text(c, M, y+2, f"{i:02}", 9, ACCENT)
        text(c, M+31, y+1, title, 12.5, INK, "Lora")
        text(c, M+228, y+2, tags["difficulty"], 9.3, SUB)
        text(c, M+335, y+2, tags["tonic"], 9.3, SUB)
        text(c, M+383, y+2, meter, 9.3, SUB)
        text(c, M+428, y+2, bpm, 9.3, SUB)
        text(c, W-M, y+2, str(page), 10, INK, align="right")
    rule(c, y-9)
    text(c, M, 43, "Tempos in quarter notes per minute", 9, SUB)
    text(c, W-M, 43, "Select a title to open the score.", 9, SUB, align="right")
    c.showPage()


def engrave(doc, tmp, index):
    measures = doc.findall(".//measure")
    title = doc.findtext(".//work-title")
    layout = LAYOUT[title]
    assert sum(map(sum, layout)) == len(measures), title
    j = 0
    for page in layout:
        for row, count in enumerate(page):
            if j:
                kind = "new-page" if row == 0 else "new-system"
                measures[j].insert(0, ET.Element("print", {kind: "yes"}))
            j += count
    doc.find(".//part-name").text = ""
    rows = max(map(len, layout))
    width = {4: 1660, 5: 1820, 6: 2030}[rows]
    tool = verovio.toolkit()
    tool.setOptions(dict(
        font="Bravura", svgTextAsPaths=True, minLastJustification=0.01,
        xmlIdChecksum=True, header="none", footer="none", breaks="encoded",
        pageWidth=width, pageHeight=round(width * (H-198) / (W-2*M)),
        spacingStaff=10, spacingSystem=8, justifyVertically=True,
        justificationSystem=3.5, justificationMaxVertical=0.42,
        pageMarginLeft=28, pageMarginRight=10,
        pageMarginTop=7, pageMarginBottom=12,
    ))
    assert tool.loadData(ET.tostring(doc.getroot(), encoding="unicode"))
    assert tool.getPageCount() == len(layout), title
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
            meter = doc.findtext(".//beats") + "/" + doc.findtext(".//beat-type")
            titles.append((title, tags, meter, bpm, len(sheets)+2))
            for n, page in enumerate(pages, 1):
                sheets.append((idx, title, tags, n, len(pages), page))

        data = BytesIO()
        c = Canvas(data, pagesize=A4, invariant=True)
        c.bookmarkPage("index")
        c.addOutlineEntry("The piano collection", "index")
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
            text(c, M, H-100, tags["tip"], min(9.5, (W-2*M)/pdfmetrics.stringWidth(tags["tip"], "Inter", 1)), SUB)
            rule(c, H-113)
            rule(c, 50)
            text(c, M, 29, "Sonora Originals     /     Return to contents", 8.5, SUB)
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
            target.compress_content_streams()
        writer.metadata = {"/Title": "The piano collection", "/Author": "Sonora Originals", "/Subject": "Sixteen original scores for solo piano", "/Creator": "Sonora"}
        OUT.parent.mkdir(parents=True, exist_ok=True)
        writer.write(OUT)
        print(f"{OUT}    {len(writer.pages)} pages")


if __name__ == "__main__":
    make()
