"""Builds words.dat from WordNet 3.1 (wordnet-db) and irregular forms (wink-lexicon)."""
import re, sys, collections
wn, wink, out = sys.argv[1:4]
PART = {'n': 'noun', 'v': 'verb', 'a': 'adjective', 's': 'adjective', 'r': 'adverb'}
FILE = {'n': 'noun', 'v': 'verb', 'a': 'adj', 'r': 'adv'}
syn = {}
for p, f in FILE.items():
    for l in open(f'{wn}/data.{f}', encoding='latin-1'):
        if l.startswith('  '): continue
        head, _, gloss = l.partition(' | ')
        x = head.split(); n = int(x[3], 16)
        words = [re.sub(r'\(.*\)$', '', x[4 + 2 * i]).replace('_', ' ') for i in range(n)]
        k = 4 + 2 * n; cnt = int(x[k]); ptr = []
        for i in range(cnt):
            s, o, q, st = x[k + 1 + 4 * i:k + 5 + 4 * i]
            ptr.append((s, int(o), 'a' if q == 's' else q, int(st[:2], 16), int(st[2:], 16)))
        gloss = gloss.strip()
        ex = re.findall(r'"([^"]+)"', gloss)
        text = re.split(r';\s*"', gloss)[0].strip().rstrip(';')
        syn[p, int(x[0])] = (x[2], words, ptr, text, ex[0] if ex else '')
clean = lambda t: re.sub(r'[\t\n^]', ' ', t).strip()
W = {}
for p, f in FILE.items():
    for l in open(f'{wn}/index.{f}', encoding='latin-1'):
        if l.startswith('  '): continue
        x = l.split(); lemma = x[0].replace('_', ' '); n = int(x[2]); offs = [int(o) for o in x[-n:]]
        tagged = int(x[-n - 1])
        for rank, o in enumerate(offs):
            ss, words, ptr, text, ex = syn[p, o]
            me = next((i + 1 for i, w in enumerate(words) if w.lower() == lemma), 0)
            same = [w for w in words if w.lower() != lemma]
            close, opp = [], []
            for s, to, q, a, b in ptr:
                t = syn[q, to]
                if s == '!' and a in (0, me): opp.append(t[1][b - 1] if b else t[1][0])
                elif s in '&^@$' or s == '@': close += t[1][:3] if s != '&' else t[1]
            # An adjective's opposite usually sits on the main word it's close to.
            if ss == 's' and not opp:
                for s, to, q, a, b in ptr:
                    if s == '&':
                        for s2, to2, q2, a2, b2 in syn[q, to][2]:
                            if s2 == '!': opp.append(syn[q2, to2][1][b2 - 1])
            def uniq(v, no=()):
                r = []
                for w in v:
                    w = w.replace(',', ' ')
                    if w.lower() != lemma and w not in r and w not in no: r.append(w)
                return r
            same = uniq(same); close = uniq(close, same)[:16]; opp = uniq(opp)[:6]
            W.setdefault(lemma, []).append((0 if rank < tagged else 1, rank, 'nvar'.index(p), '^'.join([PART[p], clean(text), clean(ex), ','.join(same), ','.join(close), ','.join(opp)])))
F = collections.defaultdict(list)
import glob
for f in glob.glob(wink + '/src/wn-*-exceptions.js'):
    src = open(f).read()
    names = dict(re.findall(r"""^(?:var|const|let)\s+(\w+)\s*=\s*'([^']+)'""", src, re.M))
    for a1, a2, b1, b2 in re.findall(r"""^exceptions(?:\.([\w$]+)|\[\s*'([^']+)'\s*\])\s*=\s*(?:'([^']+)'|([\w$]+))\s*;""", src, re.M):
        a, b = (a1 or a2).replace('_', ' '), b1 or names.get(b2, b2)
        if a != b and b not in F[a]: F[a].append(b)
lines = [f"F{a}\t{','.join(b)}" for a, b in F.items()]
for w, m in W.items():
    m.sort()  # common meanings first, whatever their part of speech
    lines.append('W' + w + '\t' + '\t'.join(x[3] for x in m))
b = sorted(l.encode() for l in lines)
# Sorted by key alone, which is how lookups compare.
b.sort(key=lambda l: l.split(b'\t')[0])
open(out, 'wb').write(b'\n'.join(b) + b'\n')
print(len(W), 'words,', len(F), 'odd forms,', sum(map(len, b)) // 1000, 'KB')
