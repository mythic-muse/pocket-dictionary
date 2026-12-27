# Pocket Dictionary

A dictionary and thesaurus for the Mantis Q40 and the NLS eReader with Leaven. Once your dictionaries are on it, it works without Wi-Fi.

## Choose your dictionaries

- Wiktionary: the most words, including slang and more modern ones
- WordNet: short, clear meanings, plus similar words and opposites
- Webster's 1913: longer, old-fashioned meanings with quotes from books

## Install it

1. Download the app and the dictionaries you want from the Releases page.
2. Copy them to a USB drive, and plug it into your display.
3. In Braille Shell, type `/opt/bin/opkg install /mnt/usb/pocket-dictionary*.ipk`
4. Restart your display.
5. Open Dictionary, choose "Get a dictionary," and pick one. It comes from the drive, so you don't need Wi-Fi.

## What it does

- Type in a word, or press a routing key on any word, to look it up.
- Get help when you're not sure how to spell a word.
- Find words by pattern. Type `dr?g*n` to find dragon.
- Save words, and go back to recent ones.
- Choose how many meanings you see for each word, and where they come from.

## How it was made

Designed and tested by Bryn. The code was written with Claude, Anthropic's AI assistant.

## Licenses

The app is free to use, change and share under the MIT License. Each dictionary has its own:
- Wiktionary: by its volunteers, CC BY-SA 3.0
- WordNet: by Princeton University, WordNet license
- Webster's 1913: public domain
