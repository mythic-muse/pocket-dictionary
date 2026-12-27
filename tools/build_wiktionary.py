"""Builds wiki.dat from a StarDict copy of Wiktionary's English: build_wiktionary.py FOLDER wiki.dat"""
import gzip, struct, glob, html, re, sys, collections
b = glob.glob(glob.escape(sys.argv[1]) + '/*.idx')[0][:-4]
D = gzip.open(b + '.dict.dz').read()
PART = {'adj': 'adjective', 'adv': 'adverb', 'intj': 'interjection', 'prep': 'preposition', 'conj': 'conjunction', 'pron': 'pronoun', 'name': 'name', 'num': 'number',
        'det': 'determiner', 'prep_phrase': 'phrase', 'abbrev': 'abbreviation', 'punct': 'punctuation', 'affix': 'affix', 'infix': 'infix'}
def clean(t):
    t = html.unescape(re.sub(r'<[^>]*>', ' ', t))
    return re.sub(r'\s+([,.;:)])', r'\1', re.sub(r'\s+', ' ', t.replace('^', ' ').replace('\t', ' '))).strip()
def key(w):
    # The same tidying the app does to what's typed.
    w = re.sub(r'\s+', ' ', w.strip().lower().replace('\u2019', "'").replace('\u2018', "'"))
    while w and not w[0].isalnum(): w = w[1:]
    while w and not w[-1].isalnum(): w = w[:-1]
    return w[:-2].strip() if w.endswith("'s") else w
# Everyday words come first, then ones with capitals.
W, caps, names = collections.defaultdict(list), collections.defaultdict(list), []
s = open(b + '.idx', 'rb').read(); i = 0
while i < len(s):
    z = s.index(b'\0', i); o, n = struct.unpack('>II', s[z + 1:z + 9]); i, w = z + 9, s[i:z].decode()
    names.append(w)
    k = key(w)
    if not k: continue
    for m in re.finditer(r'<i>([^<]*)</i>\s*<br>\s*<ol>(.*?)</ol>', D[o:o + n].decode('utf8', 'replace'), re.S):
        part = PART.get(m[1].strip(), m[1].strip().replace('_', ' ')) or 'word'
        # Polish and polish share a key, so say which one this is.
        if w != w.lower(): part = f'{clean(w)}, {part}'
        for li in re.split(r'<li>', m[2])[1:]:
            t = clean(li)
            if t: (W if w == w.lower() else caps)[k].append(f'{part}^{t}^^^^')
for k, v in caps.items(): W[k] += v
F = collections.defaultdict(list)
s = open(b + '.syn', 'rb').read(); i = 0
while i < len(s):
    z = s.index(b'\0', i); n, = struct.unpack('>I', s[z + 1:z + 5]); i, a = z + 5, s[i:z].decode()
    a, to = key(a), key(names[n])
    if a and to in W and a != to and ',' not in to and to not in F[a]: F[a].append(to)
L = [('W' + k + '\t' + '\t'.join(dict.fromkeys(v))).encode() for k, v in W.items()] + [('F' + k + '\t' + ','.join(v[:6])).encode() for k, v in F.items() if v]
# Sorted by the key alone, as the app looks for it.
L.sort(key=lambda l: l.split(b'\t')[0])
open(sys.argv[2], 'wb').write(b'\n'.join(L) + b'\n')
print(len(W), 'words', sum(map(len, W.values())), 'meanings', len(F), 'forms', sum(map(len, L)) >> 20, 'MB, longest line', max(map(len, L)))
