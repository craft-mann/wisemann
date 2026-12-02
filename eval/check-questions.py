#!/usr/bin/env python3
"""Checks eval/questions/*.jsonl against the fetched corpus (run eval/fetch-corpus.py first).

One JSON object per line:
  id        unique, e.g. "hb-001"
  lang      "en" or "vi" (the question's language)
  kind      "answerable" | "off_topic" | "false_premise"
  question  what a person would type
  gold      answerable: [{"file": ..., "quote": ...}] where quote is copied verbatim from the file
            (whitespace may differ), the shortest passage that fully supports the answer, at most 400
            characters; one entry per file when the answer needs several
  answer    answerable: the correct answer in one sentence (for the person reading a failure)
  nearest   false_premise: [{"file","quote"}] the passage that makes the premise false or shows the detail is
            missing (verbatim); off_topic has no gold or nearest
  why       false_premise: one sentence on what is wrong with the premise

The split into development and held-out thirds is by a hash of the id, never chosen by hand, so experiments on
the development questions cannot quietly tune to the held-out ones.
"""
import hashlib, json, re, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CORPUS = HERE / "data" / "corpus"
QDIR = HERE / "questions"


def norm(s):
    return re.sub(r"\s+", " ", s).strip()


def split_of(qid):
    return "held" if int(hashlib.sha256(qid.encode()).hexdigest(), 16) % 3 == 0 else "dev"


def load():
    qs = []
    for p in sorted(QDIR.glob("*.jsonl")):
        for n, line in enumerate(p.read_text().splitlines(), 1):
            if line.strip():
                q = json.loads(line)
                q["_src"] = f"{p.name}:{n}"
                qs.append(q)
    return qs


def main():
    docs = {p.name: norm(p.read_text()) for p in CORPUS.glob("*")}
    if not docs:
        sys.exit("no corpus: run eval/fetch-corpus.py first")
    errs, seen = [], set()
    qs = load()
    for q in qs:
        w = q["_src"]
        e = lambda m: errs.append(f"{w} {q.get('id')}: {m}")
        if q.get("id") in seen: e("duplicate id")
        seen.add(q.get("id"))
        if q.get("lang") not in ("en", "vi"): e("lang")
        if q.get("kind") not in ("answerable", "off_topic", "false_premise"): e("kind")
        if len(q.get("question", "")) < 8: e("question too short")
        key = "gold" if q.get("kind") == "answerable" else "nearest"
        refs = q.get(key, [])
        if q.get("kind") == "answerable":
            if not refs: e("answerable needs gold")
            if not q.get("answer"): e("answerable needs an answer")
        elif q.get("kind") == "off_topic" and refs: e("off_topic has no gold")
        elif q.get("kind") == "false_premise":
            if not refs: e("false_premise needs nearest")
            if not q.get("why"): e("false_premise needs why")
        for r in refs:
            d = docs.get(r.get("file"))
            if d is None: e(f"unknown file {r.get('file')}"); continue
            qt = norm(r.get("quote", ""))
            if len(qt) < 12: e("quote too short")
            if len(qt) > 400: e(f"quote over 400 chars ({len(qt)})")
            if qt not in d: e(f"quote not found verbatim in {r['file']}: {qt[:70]!r}")
    from collections import Counter
    c = Counter((q["kind"], q["lang"]) for q in qs if "kind" in q)
    s = Counter(split_of(q["id"]) for q in qs)
    print(f"{len(qs)} questions", dict(c), dict(s))
    for m in errs[:60]: print("ERROR", m)
    if len(errs) > 60: print(f"... and {len(errs)-60} more")
    sys.exit(1 if errs else 0)


main()
