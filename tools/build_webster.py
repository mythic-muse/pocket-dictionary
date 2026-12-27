"""Builds old.dat from the CC0 w1913 lookup build (Webster's 1913): build1913.py lookup.json.gz old.dat"""
import gzip, json, re, sys, collections
d = json.load(gzip.open(sys.argv[1]))
PART = {'n.': 'noun', 'v. t.': 'verb', 'v. i.': 'verb', 'v.': 'verb', 'a.': 'adjective', 'adv.': 'adverb', 'prep.': 'preposition',
        'conj.': 'conjunction', 'interj.': 'interjection', 'pron.': 'pronoun', 'n. pl.': 'plural noun', 'p. p.': 'past participle',
        'p. a.': 'adjective', 'imp.': 'past tense', 'prefix': 'prefix', 'suffix': 'suffix', 'pl.': 'plural noun', 'p. pr.': 'participle'}
clean = lambda t: re.sub(r'\s+', ' ', t.replace('^', ' ').replace('[Obs.]', '(obsolete)').replace('[R.]', '(rare)')).strip()
W = collections.OrderedDict()
for p in d['pages']:
    key = clean(p[1].lower().replace('\u2019', "'"))
    for e in p[2]:
        part = re.sub(r'\.(?=\w)', '. ', clean(e[0] or ''))
        first = PART.get(part) or PART.get(re.split(r'\s*[&,]\s*|\s+or\s+', part)[0], part.rstrip('.')) or 'word'
        texts = []
        for s in e[1]:
            sub = s[2] if len(s) > 2 else []
            texts.append(' '.join([s[1]] + [f'({x[0]}) {x[1]}' for x in sub]))
        # Phrases that belong to the word, such as "to set about".
        for x in e[2] if len(e) > 2 else []:
            texts.append(f"{' or '.join(x[0])}: {x[1]}")
        for t in map(clean, texts):
            if t:
                W.setdefault(key, []).append(f'{first}^{t}^^^^')
lines = sorted((f"W{k}\t" + '\t'.join(v)).encode() for k, v in W.items() if k)
open(sys.argv[2], 'wb').write(b'\n'.join(lines) + b'\n')
print(len(lines), 'words', sum(map(len, lines)) >> 20, 'MB', max(map(len, lines)))
