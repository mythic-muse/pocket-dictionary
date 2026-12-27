"""Collects the license of every Rust crate built into the app."""
import json, pathlib, subprocess, sys
root, out = sys.argv[1:3]
name = sys.argv[3] if len(sys.argv) > 3 else 'pocket-dictionary'
m = json.loads(subprocess.run(['cargo', 'metadata', '--format-version', '1', '--manifest-path', root + '/Cargo.toml',
    '--filter-platform', 'armv7-unknown-linux-gnueabihf'], check=True, capture_output=True, text=True).stdout)
by = {p['id']: p for p in m['packages']}
nodes = {n['id']: n for n in m['resolve']['nodes']}
todo, seen = [p['id'] for p in m['packages'] if p['name'] == name], set()
while todo:
    i = todo.pop()
    if i not in seen:
        seen.add(i)
        todo += [d['pkg'] for d in nodes[i]['deps'] if any(k['kind'] is None for k in d['dep_kinds'])]
text = []
mit = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
"""
apache = (pathlib.Path(root) / "data" / "apache-2.0.txt").read_text()
for p in sorted((by[i] for i in seen if by[i]['source'] or '/vendor/' in by[i]['manifest_path']), key=lambda p: p['name']):
    d = pathlib.Path(p['manifest_path']).parent
    files = sorted(f for f in d.iterdir() if f.is_file() and f.name.upper().startswith(('LICENSE', 'COPYING', 'NOTICE')))
    if not files:
        # Some leave their license in the repository. The Apache one is the same text for everyone.
        by_whom = ', '.join(p['authors']) or 'its authors'
        if p['license'] == 'MIT':
            text.append(f"{p['name']} {p['version']}, MIT\n{p['repository']}\n\nCopyright (c) {by_whom}\n\n" + mit)
            print('no file:', p['name'])
            continue
        if 'Apache-2.0' not in p['license']:
            sys.exit(f"{p['name']} has no license file")
        text.append(f"{p['name']} {p['version']}, {p['license']}, used under Apache-2.0\n{p['repository']}\nBy {by_whom}\n\n" + apache)
        print('no file:', p['name'])
        continue
    text.append(f"{p['name']} {p['version']}, {p['license']}\n\n" + '\n\n'.join(f.read_text(errors='replace') for f in files))
pathlib.Path(out).write_text(('\n\n' + '=' * 40 + '\n\n').join(text))
print(len(text), 'crates')
