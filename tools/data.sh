#!/bin/sh
# Builds the three dictionaries into data/. Needs curl, tar and Python 3.
#
#   sh tools/data.sh STARDICT_FOLDER
#
# STARDICT_FOLDER holds the English-English StarDict files from
# https://github.com/Vuizur/Wiktionary-Dictionaries. Without it, Wiktionary is skipped.
set -eu
cd "$(dirname "$0")/.."
mkdir -p data-src
get() { # file url sha256
    [ -f "data-src/$1" ] || curl -fsSL -o "data-src/$1" "$2"
    echo "$3  data-src/$1" | sha256sum -c -
}
get wordnet-db.tgz https://registry.npmjs.org/wordnet-db/-/wordnet-db-3.1.14.tgz 9b93831ae01771d02f360c1ebf3fe415ed2426a31f2201cb0943025c7403e79a
get wink.tgz https://registry.npmjs.org/wink-lexicon/-/wink-lexicon-2.2.0.tgz 91478cc47a875f0851788b074fece34c6b9bcd01cf3fb0f9454c4422005d3e38
mkdir -p data-src/wordnet data-src/wink
tar xzf data-src/wordnet-db.tgz -C data-src/wordnet
tar xzf data-src/wink.tgz -C data-src/wink
python3 -I tools/build_wordnet.py data-src/wordnet/package/dict data-src/wink/package data/words.dat
python3 -I tools/word_lists.py data/words.dat data/words.txt
# The lookup build from https://github.com/cschweda/w1913/releases, saved as data-src/lookup.json.gz.
if [ -f data-src/lookup.json.gz ]; then
    echo "a0675f4e5e32b981278c1bcd384312532b9e75b1457fcfb8a5cd52276f29380f  data-src/lookup.json.gz" | sha256sum -c -
    python3 -I tools/build_webster.py data-src/lookup.json.gz data/old.dat
    python3 -I tools/word_lists.py data/old.dat data/old.txt
else
    echo "no data-src/lookup.json.gz, so no Webster's"
fi
if [ $# -gt 0 ]; then
    python3 -I tools/build_wiktionary.py "$1" data/wiki.dat
    python3 -I tools/word_lists.py data/wiki.dat data/wiki.txt
fi
