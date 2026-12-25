#!/usr/bin/env python3
"""Confere paridade de versao, inclusive instalador Inno."""
import pathlib, re, sys
root = pathlib.Path(__file__).resolve().parent.parent
def grab(path, pattern):
    m = re.search(pattern, (root/path).read_text(errors='ignore'))
    return m.group(1) if m else None
vals = {
 'android': grab('android/app/build.gradle.kts', r'versionName = "([^"]+)"'),
 'rust': grab('rust/recomp-sync/Cargo.toml', r'(?m)^version = "([^"]+)"'),
 'rust-android': grab('rust/recomp-sync-android/Cargo.toml', r'(?m)^version = "([^"]+)"'),
 'installer': grab('rust/installer/Recomp-Save-Sync.iss', r'#define MyAppVersion "([^"]+)"'),
 'manifest': grab('rust/recomp-sync/manifest.xml', r'assemblyIdentity[^>]*version="([0-9.]+).0"'),
}
iss = (root/'rust/installer/Recomp-Save-Sync.iss').read_text(errors='ignore')
wf = (root/'.github/workflows/rust.yml').read_text(errors='ignore')
assert not re.search(r'Recomp-Save-Sync-Setup-\d', wf), 'rust.yml com versao do instalador fixa; usar glob'
code = grab('android/app/build.gradle.kts', r'versionCode = (\d+)')
print('versionCode', code)
assert 'OutputBaseFilename=Recomp-Save-Sync-Setup-{#MyAppVersion}' in iss, 'OutputBaseFilename deve derivar de MyAppVersion'
uniq = set(vals.values())
print(vals)
if len(uniq) != 1 or None in uniq:
    sys.exit('versoes divergentes')
print('paridade ok', uniq.pop(), 'instalador Recomp-Save-Sync-Setup-%s.exe' % vals['installer'])
