#!/usr/bin/env python3
"""Compare wm-eval --set results files: eval/compare.py BASE.json NEW.json [more.json]"""
import collections, json, sys
def show(name, d):
    r = d['results']; a = r['answerable/all']; f = r['false_premise/all']; o = r['off_topic/all']
    print('%-28s ans %.1f  prec %.1f  fp-not-found %.1f (cited-nearest %d)  off %.1f  lat %.1f/%.1f  misses %d %s' % (
        name, a['answered_pct'], a['citation_precision_pct'], f['not_found_pct'], f['answered_citing_nearest_passage'],
        o['not_found_pct'], d['latency_s']['median'], d['latency_s']['p95'], len(d['misses']),
        dict(collections.Counter(m['why'] for m in d['misses']))))
ds = [(p, json.load(open(p))) for p in sys.argv[1:]]
for p, d in ds: show(p.split('/')[-1], d)
base = {m['id']: m for m in ds[0][1]['misses']}
for p, d in ds[1:]:
    cur = {m['id']: m for m in d['misses']}
    print('\n%s vs %s' % (p.split('/')[-1], ds[0][0].split('/')[-1]))
    print('  fixed:', sorted(set(base) - set(cur)))
    print('  new  :', sorted(set(cur) - set(base)))
    for i in sorted(set(cur) - set(base)):
        m = cur[i]; print('    %s [%s] %s | %s' % (i, m['why'], m['question'][:70], m['answer'][:90].replace('\n', ' ')))
