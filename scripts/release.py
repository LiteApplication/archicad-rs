#!/usr/bin/env python3
"""Releases the library, and keeps it in step with Graphisoft's DevKit releases.

    release.py check                      what Graphisoft has, what the library pins
    release.py update                     pin the latest DevKit of every Archicad version
    release.py verify [28 30 ...]         tests, plus every example for every version
    release.py version 0.2.0              set the version of the library
    release.py publish [--execute]        dry run unless --execute is given

The library has its own version. Archicad versions are chosen with `v<N>` features.
"""
import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "Cargo.toml"
EXAMPLES_MANIFEST = ROOT / "examples" / "Cargo.toml"
LIBRARY_MANIFEST = ROOT / "archicad" / "Cargo.toml"
CRATES = ("archicad-codegen", "archicad", "cargo-archicad")
RELEASES = "https://api.github.com/repos/GRAPHISOFT/archicad-api-devkit/releases?per_page=100"
ASSET = re.compile(r"API\.Development\.Kit\.(WIN|MAC)\.(\d+)\.(\d+)\.zip")


def fetch(url):
    request = urllib.request.Request(url, headers={"User-Agent": "archicad-rs-release-script"})
    with urllib.request.urlopen(request, timeout=30) as response:
        return json.load(response)


def devkits():
    """{(archicad, build): {"win": url, "mac": url}} for releases that have both."""
    found = {}
    for release in fetch(RELEASES):
        if release["draft"] or release["prerelease"]:
            continue
        for asset in release["assets"]:
            match = ASSET.fullmatch(asset["name"])
            if match:
                key = (int(match[2]), int(match[3]))
                found.setdefault(key, {})[match[1].lower()] = asset["browser_download_url"]
    # Older DevKits are not supported.
    return {k: v for k, v in found.items() if len(v) == 2 and k[0] >= 25}


def published(crate="archicad"):
    try:
        data = fetch(f"https://crates.io/api/v1/crates/{crate}")
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return []
        raise
    return [v["num"] for v in data["versions"]]


def current_version():
    return re.search(r'^version = "([^"]+)"', MANIFEST.read_text(), re.M)[1]


def check(_):
    released = published()
    print(f"workspace version: {current_version()}")
    print("DevKit     on crates.io")
    for archicad, build in sorted(devkits(), reverse=True):
        matching = [v for v in released if v.startswith(f"{archicad}.{build}.")]
        print(f"{archicad}.{build:<6} {', '.join(matching) or '-'}")


def pinned():
    """{archicad: build} for the versions the library offers."""
    urls = re.findall(r"API\.Development\.Kit\.WIN\.(\d+)\.(\d+)\.zip", LIBRARY_MANIFEST.read_text())
    return {int(archicad): int(build) for archicad, build in urls}


def latest_devkits():
    """{archicad: ((archicad, build), urls)}, the newest build of each version."""
    return {key[0]: (key, urls) for key, urls in sorted(devkits().items())}


def check(_):
    ours = pinned()
    print(f"library version: {current_version()} (on crates.io: {', '.join(published()) or '-'})")
    print("Archicad  pinned      latest")
    for archicad, ((_, build), _urls) in sorted(latest_devkits().items(), reverse=True):
        have = f"{archicad}.{ours[archicad]}" if archicad in ours else "-"
        print(f"{archicad:<9} {have:<11} {archicad}.{build}")


def replace(text, pattern, value, path):
    text, count = re.subn(pattern, value, text, count=1, flags=re.M)
    if count != 1:
        sys.exit(f"{path}: nothing matches {pattern}")
    return text


def update(_):
    text = LIBRARY_MANIFEST.read_text()
    for archicad, ((_, build), urls) in sorted(latest_devkits().items()):
        section = f"[package.metadata.devkit.v{archicad}]\nwin = \"{urls['win']}\"\nmac = \"{urls['mac']}\"\n"
        existing = rf"^\[package\.metadata\.devkit\.v{archicad}\]\nwin = .*\nmac = .*\n"
        if re.search(existing, text, re.M):
            text = replace(text, existing, section, LIBRARY_MANIFEST)
        else:  # a new Archicad: it gets a feature too
            text = replace(text, r"^\[features\]\n", f"[features]\nv{archicad} = []\n", LIBRARY_MANIFEST)
            text = replace(text, r"^\[package\.metadata\.docs\.rs\]", section + "\n[package.metadata.docs.rs]", LIBRARY_MANIFEST)
    changed = text != LIBRARY_MANIFEST.read_text()
    LIBRARY_MANIFEST.write_text(text)
    print("DevKits updated: now run 'release.py verify'" if changed else "already up to date")


def version(args):
    if not re.fullmatch(r"\d+\.\d+\.\d+", args.version):
        sys.exit("give a version such as 0.2.0")
    manifest = replace(MANIFEST.read_text(), r'^version = "[^"]+"', f'version = "{args.version}"', MANIFEST)
    manifest = replace(manifest, r'(^archicad-codegen = .*version = )"=[^"]+"', rf'\g<1>"={args.version}"', MANIFEST)
    MANIFEST.write_text(manifest)


def run(*command, cwd=ROOT, env=None):
    print("+", " ".join(map(str, command)), flush=True)
    subprocess.run([str(c) for c in command], cwd=cwd, env=env, check=True)


def verify(args):
    """Builds the examples for every Archicad version, which is what catches API differences."""
    versions = args.versions or sorted(pinned())
    run("cargo", "test", "--workspace")
    original = EXAMPLES_MANIFEST.read_text()
    with tempfile.TemporaryDirectory() as install:
        run("cargo", "install", "--path", "cargo-archicad", "--root", install, "--force")
        env = dict(os.environ, PATH=f"{Path(install) / 'bin'}{os.pathsep}{os.environ['PATH']}")
        env.pop("ARCHICAD_DEVKIT", None)  # the pinned DevKits must be the ones tested
        command = "build-extension-macos" if sys.platform == "darwin" else "build-extension-win"
        try:
            for archicad in versions:
                EXAMPLES_MANIFEST.write_text(replace(original, r'(^archicad = .*features = )\["v\d+"\]', rf'\g<1>["v{archicad}"]', EXAMPLES_MANIFEST))
                for example in sorted((ROOT / "examples").glob("*/Cargo.toml")):
                    run("cargo", command, cwd=example.parent, env=env)
        finally:
            EXAMPLES_MANIFEST.write_text(original)
    if sys.platform != "darwin":
        print("note: the macOS build was not verified; run 'release.py verify' on a Mac too")


def require_publishable():
    dirty = subprocess.run(["git", "status", "--porcelain"], cwd=ROOT, capture_output=True, text=True, check=True)
    if dirty.stdout.strip():
        sys.exit("commit your changes first")


def upload(crates, *flags):
    command = ["cargo", "publish", *flags]
    for crate in crates:
        command += ["-p", crate]
    run(*command)


def publish(args):
    # The library does not build without a version feature, so cargo is told one to check with.
    newest = f"archicad/v{max(pinned())}"
    if not args.execute:
        upload(CRATES, "--dry-run", "--allow-dirty", "--features", newest)
        return
    require_publishable()
    # Only what is missing, so that an interrupted upload can be run again.
    missing = [c for c in CRATES if current_version() not in published(c)]
    if not missing:
        sys.exit(f"{current_version()} is already on crates.io")
    upload(missing, *(["--features", newest] if "archicad" in missing else []))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(required=True)
    commands.add_parser("check").set_defaults(run=check)
    commands.add_parser("update").set_defaults(run=update)
    p = commands.add_parser("verify")
    p.add_argument("versions", nargs="*", type=int)
    p.set_defaults(run=verify)
    p = commands.add_parser("version")
    p.add_argument("version")
    p.set_defaults(run=version)
    p = commands.add_parser("publish")
    p.add_argument("--execute", action="store_true", help="really upload to crates.io (cannot be undone)")
    p.set_defaults(run=publish)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
