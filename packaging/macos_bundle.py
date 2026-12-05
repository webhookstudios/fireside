#!/usr/bin/env python3
"""Puts libmpv and every library it needs into the app, for both kinds of Mac.

    macos_bundle.py Fireside.app arm64=PREFIX x86_64=PREFIX

Each PREFIX is a conda-forge environment holding mpv for that processor. The libraries
are copied out, pointed at each other, and joined into universal files, so the app runs
on any Mac with nothing else installed.
"""
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

app = pathlib.Path(sys.argv[1])
prefixes = {arch: pathlib.Path(path).resolve() for arch, path in (a.split('=', 1) for a in sys.argv[2:])}
frameworks = app / 'Contents' / 'Frameworks'
licenses = app / 'Contents' / 'Resources' / 'licenses'


def run(*args):
    subprocess.run([str(a) for a in args], check=True)


def output(*args):
    return subprocess.check_output([str(a) for a in args], text=True)


def needs(library):
    lines = output('otool', '-L', library).splitlines()[1:]
    return [line.strip().split(' (compatibility')[0] for line in lines if line.strip()]


def rpaths(library):
    found = re.findall(r'cmd LC_RPATH\n\s+cmdsize \d+\n\s+path (.+?) \(offset', output('otool', '-l', library))
    return found


def find(reference, origin, prefix):
    """The file a library reference means, seen from where the library came from."""
    if reference.startswith('/'):
        return pathlib.Path(reference)
    rest = reference.split('/', 1)[1]
    places = []
    if reference.startswith(('@loader_path/', '@executable_path/')):
        places.append(origin.parent)
    for path in rpaths(origin):
        places.append(pathlib.Path(path.replace('@loader_path', str(origin.parent))))
    places += [origin.parent, prefix / 'lib']
    for place in places:
        if (place / rest).exists():
            return place / rest
    sys.exit(f'cannot find {reference}, needed by {origin}')


def gather(prefix, into):
    """Copies libmpv and all it needs from `prefix` into `into`; returns where each
    copy came from."""
    into.mkdir(parents=True)
    first = prefix / 'lib' / 'libmpv.2.dylib'
    if not first.exists():
        sys.exit(f'there is no libmpv in {prefix}')
    origins = {first.name: first.resolve()}
    shutil.copy(first.resolve(), into / first.name)
    waiting = [first.name]
    while waiting:
        name = waiting.pop()
        copy, origin = into / name, origins[name]
        os.chmod(copy, 0o755)
        for reference in needs(copy):
            if reference.startswith(('/usr/lib/', '/System/')):
                continue
            wanted = pathlib.Path(reference).name
            if wanted == name:
                continue
            if wanted not in origins:
                source = find(reference, origin, prefix).resolve()
                if not source.is_relative_to(prefix):
                    sys.exit(f'{name} wants {source}, which is outside {prefix}')
                origins[wanted] = source
                shutil.copy(source, into / wanted)
                waiting.append(wanted)
            run('install_name_tool', '-change', reference, f'@loader_path/{wanted}', copy)
        run('install_name_tool', '-id', f'@loader_path/{name}', copy)
    return origins


def packages_of(prefix, origins):
    """The conda packages the copied files belong to."""
    wanted = {str(path.relative_to(prefix)) for path in origins.values()}
    found = {}
    for record in (prefix / 'conda-meta').glob('*.json'):
        info = json.loads(record.read_text())
        if wanted & set(info.get('files', [])):
            found[info['name']] = info
    return found


frameworks.mkdir(parents=True, exist_ok=True)
licenses.mkdir(parents=True, exist_ok=True)
with tempfile.TemporaryDirectory() as work:
    gathered = {}
    listing = ['The libraries in Contents/Frameworks come from conda-forge. Their source code and',
               'build recipes are at https://github.com/conda-forge, one "-feedstock" per package.', '']
    for arch, prefix in prefixes.items():
        staging = pathlib.Path(work) / arch
        origins = gather(prefix, staging)
        gathered[arch] = staging
        listing.append(f'For {arch}:')
        for name, info in sorted(packages_of(prefix, origins).items()):
            listing.append(f'  {name} {info["version"]} ({info.get("license", "see its license file")})')
            texts = pathlib.Path(info.get('extracted_package_dir', '')) / 'info' / 'licenses'
            if texts.is_dir():
                shutil.copytree(texts, licenses / name, dirs_exist_ok=True)
        listing.append('')
    (licenses / 'bundled-libraries.txt').write_text('\n'.join(listing))

    names = sorted({file.name for staging in gathered.values() for file in staging.iterdir()})
    both = 0
    for name in names:
        slices = [staging / name for staging in gathered.values() if (staging / name).exists()]
        if len(slices) > 1:
            run('lipo', '-create', *slices, '-output', frameworks / name)
            both += 1
        else:
            # Needed on one kind of Mac only.
            shutil.copy(slices[0], frameworks / name)

for library in frameworks.glob('*.dylib'):
    run('codesign', '--force', '--sign', '-', library)
print(f'Bundled {len(names)} libraries, {both} of them for both kinds of Mac')
