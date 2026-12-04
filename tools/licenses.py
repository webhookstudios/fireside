#!/usr/bin/env python3
"""Writes app/assets/third-party.txt: every Rust library built into Fireside, with its
license texts and notices, taken from the copies cargo downloaded.

Run it again whenever the dependencies change (build-deb.sh does).
"""
import json
import pathlib
import re
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / 'app' / 'assets' / 'third-party.txt'
NAMES = re.compile(r'^(licen[cs]e|copying|notice|unlicense|copyright|ofl|ufl)([-_. ].*)?$', re.I)


def notices(folder):
    """License and notice files at the top of a library, and beside any fonts it carries."""
    found = []
    for place in (folder, folder / 'fonts'):
        if place.is_dir():
            found += [p for p in sorted(place.iterdir())
                      if p.is_file() and p.suffix.lower() not in ('.rs', '.ttf', '.otf') and NAMES.match(p.name)]
    return found


def main():
    data = json.loads(subprocess.check_output(
        ['cargo', 'metadata', '--format-version', '1', '--locked'], cwd=ROOT))
    used = {node['id'] for node in data['resolve']['nodes']}
    libraries = sorted((p for p in data['packages'] if p['id'] in used and p['source']),
                       key=lambda p: (p['name'], p['version']))
    listing, texts, bare = [], {}, []
    for library in libraries:
        label = f"{library['name']} {library['version']}"
        listing.append(f"{label} — {library.get('license') or 'see its license file'}")
        files = notices(pathlib.Path(library['manifest_path']).parent)
        for file in files:
            text = file.read_text(encoding='utf-8', errors='replace').strip().replace('\r\n', '\n')
            texts.setdefault(text, []).append(f'{label} ({file.name})')
        if not files:
            who = ', '.join(re.sub(r'\s*<[^>]*>', '', a) for a in library.get('authors') or []) or 'its authors'
            bare.append(f"{label}: copyright {who}. {library.get('license')}. {library.get('repository') or ''}".strip())

    out = ['LIBRARIES BUILT INTO FIRESIDE', '', *listing, '']
    if bare:
        out += ['', 'These come without a license file of their own; the texts of the licenses',
                'they name appear below.', '', *bare, '']
    for text, owners in sorted(texts.items(), key=lambda item: item[1][0].lower()):
        out += ['', '=' * 72, *owners, '=' * 72, '', text, '']
    # No tabs and no very long lines, so the in-app reader can show it line by line.
    lines = []
    for line in '\n'.join(out).replace('\t', '    ').split('\n'):
        line = line.rstrip()
        while len(line) > 90:
            cut = line.rfind(' ', 0, 90)
            cut = cut if cut > 40 else 90
            lines.append(line[:cut])
            line = line[cut:].lstrip()
        lines.append(line)
    OUT.write_text('\n'.join(lines) + '\n', encoding='utf-8')
    print(f'Wrote {OUT.relative_to(ROOT)}: {len(libraries)} libraries, {len(texts)} license texts')


if __name__ == '__main__':
    main()
