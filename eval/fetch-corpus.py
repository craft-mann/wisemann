#!/usr/bin/env python3
"""Downloads the public document corpus for the answer-quality evaluation into eval/data/corpus (not committed).

Sources, all public and fetched from their original host, never redistributed here:
  * Basecamp employee handbook (GitHub, pinned commit): HR policy text, Markdown.
  * SEC EDGAR exhibits (public filings): contracts, a severance plan, an employment letter.
  * Vietnam's Labour Code 2019 (vi.wikisource.org, pinned revisions): Vietnamese legal text.

Every download is checked against the SHA-256 in eval/corpus.json. `--pin` fills in the checksums of a
first run (do this once when adding a source, then review the diff). The text files written here are what
the evaluation indexes; questions in eval/questions.jsonl quote them verbatim (`eval/check-questions.py`).
"""
import hashlib, html, json, re, subprocess, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE / "data" / "corpus"
UA = "wisemann-eval-fetch"


def get(url, params=None):
    cmd = ["curl", "-fsSL", "-m", "90", "-A", UA]
    if params:
        cmd += ["-G"] + [a for k, v in params.items() for a in ("--data-urlencode", f"{k}={v}")]
    cmd.append(url)
    return subprocess.run(cmd, check=True, capture_output=True).stdout


def html_to_text(raw: bytes) -> str:
    s = raw.decode("utf-8", "ignore")
    s = re.sub(r"(?is)<(script|style)[^>]*>.*?</\1>", " ", s)
    s = re.sub(r"(?i)<br\s*/?>|</(p|div|tr|li|h[1-6]|table)>", "\n", s)
    s = re.sub(r"<[^>]+>", " ", s)
    s = html.unescape(s).replace("\xa0", " ")
    lines = [re.sub(r"[ \t]+", " ", l).strip() for l in s.split("\n")]
    out, blank = [], 0
    for l in lines:
        if l:
            out.append(l); blank = 0
        elif not blank:
            out.append(""); blank = 1
    return "\n".join(out).strip() + "\n"


def wikisource_text(raw: bytes) -> str:
    d = json.loads(raw)
    page = d["parse"]
    t = html_to_text(page["text"]["*"].encode())
    return page["title"].split("/")[-1] + "\n\n" + t


def main():
    manifest = json.loads((HERE / "corpus.json").read_text())
    pin = "--pin" in sys.argv
    OUT.mkdir(parents=True, exist_ok=True)
    bad = 0
    for doc in manifest["documents"]:
        if doc["kind"] == "github":
            raw = get(doc["url"])
        elif doc["kind"] == "sec":
            raw = get(doc["url"])
        else:  # wikisource: a pinned revision rendered as HTML by the MediaWiki API
            raw = get("https://vi.wikisource.org/w/api.php", {"action": "parse", "oldid": doc["revision"], "prop": "text|displaytitle", "format": "json", "disableeditsection": "1", "disablelimitreport": "1"})
        digest = hashlib.sha256(raw).hexdigest()
        if pin:
            doc["sha256"] = digest
        elif doc.get("sha256") != digest:
            print(f"checksum mismatch for {doc['file']}: {digest}", file=sys.stderr); bad += 1; continue
        text = raw.decode() if doc["kind"] == "github" else (wikisource_text(raw) if doc["kind"] == "wikisource" else html_to_text(raw))
        (OUT / doc["file"]).write_text(text)
        print(f"ok: {doc['file']} ({len(text)} chars)")
    if pin:
        (HERE / "corpus.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n")
    sys.exit(1 if bad else 0)


main()
