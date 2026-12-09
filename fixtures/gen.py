#!/usr/bin/env python3
"""Regenerates fixtures/docs: a tiny corpus with known locations, one file per supported type.
Facts planted in each file are asserted by tests (page numbers, sections), so keep them stable."""
import zipfile, pathlib, sys

out = pathlib.Path(__file__).parent / "docs"
out.mkdir(exist_ok=True)


def z(name, files):
    with zipfile.ZipFile(out / name, "w", zipfile.ZIP_DEFLATED) as f:
        for k, v in files.items():
            f.writestr(k, v)


def pdf(name, pages):
    """pages: list of text (None = a page with no text, like a scan)."""
    objs = []
    n = len(pages)
    kids = " ".join(f"{3 + 2 * i} 0 R" for i in range(n))
    objs.append("<< /Type /Catalog /Pages 2 0 R >>")
    objs.append(f"<< /Type /Pages /Kids [{kids}] /Count {n} >>")
    font_id = 3 + 2 * n
    for i, t in enumerate(pages):
        pid, cid = 3 + 2 * i, 4 + 2 * i
        objs.append(
            f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents {cid} 0 R "
            f"/Resources << /Font << /F1 {font_id} 0 R >> >> >>"
        )
        stream = "" if t is None else f"BT /F1 12 Tf 72 700 Td ({t}) Tj ET"
        objs.append(f"<< /Length {len(stream)} >>\nstream\n{stream}\nendstream")
    objs.append("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    body = b"%PDF-1.4\n"
    offs = []
    for i, o in enumerate(objs, 1):
        offs.append(len(body))
        body += f"{i} 0 obj\n{o}\nendobj\n".encode()
    xref = len(body)
    body += f"xref\n0 {len(objs) + 1}\n0000000000 65535 f \n".encode()
    for o in offs:
        body += f"{o:010d} 00000 n \n".encode()
    body += f"trailer\n<< /Size {len(objs) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode()
    (out / name).write_bytes(body)


W = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"'
z("contract.docx", {
    "[Content_Types].xml": '<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>',
    "word/document.xml": f'<?xml version="1.0"?><w:document {W}><w:body>'
    '<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Termination</w:t></w:r></w:p>'
    '<w:p><w:r><w:t>Either party may terminate with thirty days written notice.</w:t></w:r></w:p>'
    '<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Liability</w:t></w:r></w:p>'
    '<w:p><w:r><w:t>Liability is capped at twelve months of fees.</w:t></w:r></w:p>'
    '</w:body></w:document>',
})

A = 'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"'
def slide(text):
    return f'<?xml version="1.0"?><p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" {A}><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>{text}</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>'
z("roadmap.pptx", {
    "[Content_Types].xml": '<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>',
    "ppt/slides/slide1.xml": slide("Vision for the next year"),
    "ppt/slides/slide2.xml": slide("Launch is planned for September"),
    "ppt/slides/slide10.xml": slide("Appendix of risks"),
})

z("budget.xlsx", {
    "[Content_Types].xml": '<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>',
    "_rels/.rels": '<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>',
    "xl/workbook.xml": '<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Q3 Budget" sheetId="1" r:id="rId1"/></sheets></workbook>',
    "xl/_rels/workbook.xml.rels": '<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>',
    "xl/worksheets/sheet1.xml": '<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>'
    '<row r="1"><c r="A1" t="inlineStr"><is><t>Item</t></is></c><c r="B1" t="inlineStr"><is><t>Cost</t></is></c></row>'
    '<row r="2"><c r="A2" t="inlineStr"><is><t>Hosting</t></is></c><c r="B2"><v>1200</v></c></row>'
    '</sheetData></worksheet>',
})

pdf("handbook.pdf", ["Employees receive twenty five days of annual leave", "Remote work needs manager approval"])
pdf("scan.pdf", [None, None])

(out / "notes.md").write_text("# Onboarding\n\nNew hires get a laptop on day one.\n\n## Security\n\nUse the password manager for every account.\n")
(out / "readme.txt").write_text("The office is closed on public holidays.\n\nVisitors must sign in at reception.\n")
(out / "policy.html").write_text("<html><body><h1>Travel policy</h1><p>Book flights through the approved portal.</p><h2>Expenses</h2><p>Submit receipts within thirty days.</p></body></html>")
(out / "kickoff.eml").write_text("From: a@example.com\nTo: b@example.com\nSubject: Project kickoff\nContent-Type: text/plain\n\nThe kickoff meeting is on Monday at ten.\n\nBring the signed charter.\n")
(out / "broken.png").write_bytes(b"\x89PNG\r\n\x1a\n")  # an image that cannot be read: recognition fails (FR-COL-08)
(out / "drawing.gif").write_bytes(b"GIF89a")  # unsupported type
print("fixtures written to", out)
