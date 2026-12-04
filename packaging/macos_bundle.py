#!/usr/bin/env python3
"""Copies libmpv and every library it needs (from Homebrew) into the app, and points
them at each other, so the app runs on a Mac with nothing else installed.

    macos_bundle.py Fireside.app /path/to/libmpv.2.dylib
"""
import os
import pathlib
import re
import shutil
import subprocess
import sys

app = pathlib.Path(sys.argv[1])
frameworks = app / 'Contents' / 'Frameworks'
licenses = app / 'Contents' / 'Resources' / 'licenses'
prefix = pathlib.Path(subprocess.check_output(['brew', '--prefix'], text=True).strip())


def run(*args):
    subprocess.run(args, check=True)


def needs(library):
    lines = subprocess.check_output(['otool', '-L', str(library)], text=True).splitlines()[1:]
    return [line.strip().split(' (compatibility')[0] for line in lines if line.strip()]


def rpaths(library):
    out = subprocess.check_output(['otool', '-l', str(library)], text=True)
    return re.findall(r'cmd LC_RPATH\n\s+cmdsize \d+\n\s+path (.+?) \(offset', out)


def find(reference, origin):
    """The file a library reference means, seen from where the library came from."""
    if reference.startswith('/'):
        return pathlib.Path(reference)
    name = reference.split('/', 1)[1]
    places = []
    if reference.startswith(('@loader_path/', '@executable_path/')):
        places.append(origin.parent)
    for path in rpaths(origin):
        places.append(pathlib.Path(path.replace('@loader_path', str(origin.parent))))
    places += [origin.parent, prefix / 'lib']
    for place in places:
        if (place / name).exists():
            return place / name
    found = sorted(prefix.glob(f'opt/*/lib/{pathlib.Path(name).name}'))
    if found:
        return found[0]
    sys.exit(f'cannot find {reference}, needed by {origin}')


frameworks.mkdir(parents=True, exist_ok=True)
first = pathlib.Path(sys.argv[2]).resolve()
origins = {'libmpv.2.dylib': first}
shutil.copy(first, frameworks / 'libmpv.2.dylib')
waiting = ['libmpv.2.dylib']
while waiting:
    name = waiting.pop()
    copy, origin = frameworks / name, origins[name]
    os.chmod(copy, 0o755)
    own = needs(copy)
    for reference in own:
        if reference.startswith(('/usr/lib/', '/System/')):
            continue
        wanted = pathlib.Path(reference).name
        if wanted != name and wanted not in origins:
            source = find(reference, origin).resolve()
            origins[wanted] = source
            shutil.copy(source, frameworks / wanted)
            waiting.append(wanted)
        if wanted != name:
            run('install_name_tool', '-change', reference, f'@loader_path/{wanted}', str(copy))
    run('install_name_tool', '-id', f'@loader_path/{name}', str(copy))

# Which Homebrew packages these came from, with their license files.
licenses.mkdir(parents=True, exist_ok=True)
packages = {}
for source in origins.values():
    parts = source.parts
    if 'Cellar' in parts:
        at = parts.index('Cellar')
        packages[parts[at + 1]] = (parts[at + 2], pathlib.Path(*parts[:at + 3]))
listing = ['The libraries in Contents/Frameworks come from Homebrew. Their source code and build',
           'recipes, for these versions, are at https://github.com/Homebrew/homebrew-core', '']
for package, (version, folder) in sorted(packages.items()):
    listing.append(f'{package} {version}')
    for file in folder.iterdir():
        if file.is_file() and re.match(r'(licen[cs]e|copying|notice)', file.name, re.I):
            (licenses / package).mkdir(exist_ok=True)
            shutil.copy(file, licenses / package / file.name)
(licenses / 'bundled-libraries.txt').write_text('\n'.join(listing) + '\n')

for library in frameworks.glob('*.dylib'):
    run('codesign', '--force', '--sign', '-', str(library))
print(f'Bundled {len(origins)} libraries from {len(packages)} packages')
