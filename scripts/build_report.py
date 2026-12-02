#!/usr/bin/env python3
"""Build a screenshot report PDF from a JSON manifest.

WHY
    The capture tooling produces many PNGs (`capture_tui.py`). This turns them
    into one reviewable document: a cover page with an index table, then one
    page per entry showing the file name, line count, run command, a short
    description, and the screenshot(s) with captions.

USAGE
    uv run --no-project --with reportlab --with pillow python scripts/build_report.py \\
        --manifest reports/manifest.json --out reports/capture.pdf

MANIFEST
    {
      "title": "Lokarta — Capture Report",
      "subtitle": "one line under the title",
      "intro": "optional paragraph on the cover page",
      "entries": [
        {
          "name": "ui_v08.py",
          "kind": "monolith",              # optional tag beside the name
          "lines": 7000,                   # optional
          "run": "python3.14 ui_v08.py",   # optional
          "description": "What this is and what the shots show.",
          "notes": "optional short line",
          "shots": [
            {"path": "/abs/or/relative.png", "caption": "Title screen"}
          ]
        }
      ]
    }

    Screenshots are scaled to the page width (or halved when an entry has
    two) and never upscaled past the text column. Missing files are reported
    inline instead of aborting the build.

NOTE
    Text is XML-escaped before it reaches ReportLab, so descriptions may
    contain `&`, `<`, `>` and arrows without breaking the PDF.
"""
from __future__ import annotations

import argparse
import json
import os
import sys
from xml.sax.saxutils import escape

from PIL import Image as PILImage
from reportlab.lib import colors
from reportlab.lib.enums import TA_LEFT
from reportlab.lib.pagesizes import letter
from reportlab.lib.styles import ParagraphStyle, getSampleStyleSheet
from reportlab.lib.units import inch
from reportlab.platypus import (
    Image, KeepTogether, PageBreak, Paragraph, SimpleDocTemplate, Spacer, Table,
    TableStyle,
)

PAGE_W, PAGE_H = letter
MARGIN = 0.6 * inch
MAX_W = PAGE_W - 2 * MARGIN
# Vertical room left for images after the entry header + description.
IMAGE_BUDGET = PAGE_H - 2 * MARGIN - 1.55 * inch


def styles() -> dict[str, ParagraphStyle]:
    """Report typography: monospace headers (terminal theme), serif body."""
    ss = getSampleStyleSheet()
    body = ParagraphStyle("body", parent=ss["BodyText"], fontName="Helvetica",
                          fontSize=9.5, leading=13, spaceAfter=5)
    return {
        "h1": ParagraphStyle("h1", parent=ss["Title"], fontName="Courier-Bold",
                            fontSize=22, leading=26, alignment=TA_LEFT, spaceAfter=6),
        "h2": ParagraphStyle("h2", parent=ss["Heading2"], fontName="Courier-Bold",
                            fontSize=13, leading=16, spaceBefore=2, spaceAfter=4),
        "body": body,
        "small": ParagraphStyle("small", parent=body, fontName="Courier",
                                fontSize=8, leading=10.5,
                                textColor=colors.HexColor("#555555")),
        "cap": ParagraphStyle("cap", parent=body, fontName="Helvetica-Oblique",
                              fontSize=8, leading=10,
                              textColor=colors.HexColor("#444444"), spaceBefore=2),
        "quote": ParagraphStyle("quote", parent=body, fontSize=9, leading=12,
                                leftIndent=10,
                                textColor=colors.HexColor("#333333")),
    }


def cover(story: list, data: dict, st: dict) -> None:
    """Title, intro, and the index table of captured entries."""
    story.append(Paragraph(escape(data.get("title", "Capture Report")), st["h1"]))
    if data.get("subtitle"):
        story.append(Paragraph(escape(data["subtitle"]), st["body"]))
    story.append(Spacer(1, 8))
    if data.get("intro"):
        story.append(Paragraph(escape(data["intro"]), st["body"]))
    story.append(Spacer(1, 12))

    entries = data.get("entries", [])
    story.append(Paragraph(f"{len(entries)} files captured", st["small"]))
    story.append(Spacer(1, 4))

    rows = [["#", "File", "Tag", "LOC"]]
    for i, entry in enumerate(entries, 1):
        rows.append([str(i), escape(entry.get("name", "?")),
                     escape(entry.get("kind", "")),
                     str(entry.get("lines", "")) if entry.get("lines") else ""])
    table = Table(rows, colWidths=[0.3 * inch, 4.0 * inch, 1.5 * inch, 0.8 * inch])
    table.setStyle(TableStyle([
        ("FONT", (0, 0), (-1, -1), "Courier", 7.5),
        ("FONT", (0, 0), (-1, 0), "Courier-Bold", 7.5),
        ("TEXTCOLOR", (0, 0), (-1, 0), colors.white),
        ("BACKGROUND", (0, 0), (-1, 0), colors.HexColor("#222222")),
        ("ROWBACKGROUNDS", (0, 1), (-1, -1), [colors.white, colors.HexColor("#f4f2ee")]),
        ("GRID", (0, 0), (-1, -1), 0.25, colors.HexColor("#bbbbbb")),
        ("VALIGN", (0, 0), (-1, -1), "TOP"),
        ("LEFTPADDING", (0, 0), (-1, -1), 3),
    ]))
    story.append(table)
    story.append(PageBreak())


def entry_block(entry: dict, st: dict) -> list:
    """Header + description + images for one manifest entry."""
    block: list = []
    name = escape(entry.get("name", "?"))
    tag = f" [{escape(entry['kind'])}]" if entry.get("kind") else ""
    block.append(Paragraph(name + tag, st["h2"]))
    if entry.get("lines"):
        block.append(Paragraph(f"{entry['lines']:,} lines", st["small"]))
    if entry.get("run"):
        block.append(Paragraph("run: " + escape(entry["run"]), st["small"]))
    block.append(Spacer(1, 4))
    if entry.get("description"):
        block.append(Paragraph(escape(entry["description"]), st["quote"]))
        block.append(Spacer(1, 4))
    if entry.get("notes"):
        block.append(Paragraph(escape(entry["notes"]), st["small"]))
        block.append(Spacer(1, 4))

    shots = entry.get("shots", [])
    for shot in shots:
        path = shot["path"]
        if not os.path.exists(path):
            block.append(Paragraph(f"[missing screenshot: {escape(path)}]", st["small"]))
            continue
        with PILImage.open(path) as im:
            iw, ih = im.size
        aspect = ih / iw
        budget = IMAGE_BUDGET / min(len(shots), 2) - 0.15 * inch if len(shots) > 1 else IMAGE_BUDGET
        width, height = MAX_W, MAX_W * aspect
        if height > budget:  # preserve aspect ratio, fit height budget
            height, width = budget, budget / aspect
        block.append(Image(path, width=width, height=height))
        if shot.get("caption"):
            block.append(Paragraph(escape(shot["caption"]), st["cap"]))
        block.append(Spacer(1, 6))
    return block


def build(manifest: str, out: str) -> None:
    with open(manifest, encoding="utf-8") as fh:
        data = json.load(fh)
    doc = SimpleDocTemplate(
        out, pagesize=letter,
        leftMargin=MARGIN, rightMargin=MARGIN,
        topMargin=MARGIN, bottomMargin=MARGIN,
        title=data.get("title", "Capture Report"),
        author="Lokarta capture report",
    )
    st = styles()
    story: list = []
    cover(story, data, st)
    for entry in data.get("entries", []):
        block = entry_block(entry, st)
        # Keep short entries on one page; let multi-shot entries flow.
        if len(entry.get("shots", [])) <= 1:
            story.append(KeepTogether(block))
        else:
            story.extend(block)
        story.append(PageBreak())

    def footer(canvas, _doc):
        canvas.saveState()
        canvas.setFont("Courier", 7)
        canvas.setFillColor(colors.HexColor("#777777"))
        canvas.drawString(MARGIN, 0.35 * inch,
                          data.get("title", "Capture report")[:90])
        canvas.drawRightString(PAGE_W - MARGIN, 0.35 * inch,
                               f"page {canvas.getPageNumber()}")
        canvas.restoreState()

    doc.build(story, onFirstPage=footer, onLaterPages=footer)
    print("wrote", out)


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--manifest", required=True, help="path to the JSON manifest")
    ap.add_argument("--out", required=True, help="path to write the PDF")
    args = ap.parse_args()
    if not os.path.exists(args.manifest):
        print(f"manifest not found: {args.manifest}", file=sys.stderr)
        return 1
    build(args.manifest, args.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
