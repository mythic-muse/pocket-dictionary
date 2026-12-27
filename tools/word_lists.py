"""The words of one dictionary, one to a line, for patterns and spelling help: word_lists.py FILE.dat LIST.txt
Phrases are left out of a big one, since every line is read for each search."""
import re, sys
words = [l.split('\t', 1)[0][1:].rstrip('\n') for l in open(sys.argv[1], encoding='utf-8') if l.startswith('W')]
if len(words) > 200_000: words = [w for w in words if re.fullmatch(r"[^\W\d_]([^\W\d_]|['’-])*", w)]
open(sys.argv[2], 'w', encoding='utf-8').write(''.join(w + '\n' for w in sorted(set(words))))
