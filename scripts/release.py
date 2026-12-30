#!/usr/bin/env python3
"""Keeps the published crates in step with Graphisoft's DevKit releases.

    release.py check                      what Graphisoft has, what crates.io has
    release.py prepare 30.3000            pin that DevKit, set the version, verify
    release.py verify                     tests, plus a real add-on build
    release.py publish [--execute]        dry run unless --execute is given
    release.py publish-all [--execute]    one release per Archicad version, each with
                                          its latest DevKit

Versions are <Archicad version>.<DevKit build>.<library patch>.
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
    # The generator targets the API introduced with Archicad 27.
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


def replace(text, pattern, value, path):
    text, count = re.subn(pattern, value, text, count=1, flags=re.M)
    if count != 1:
        sys.exit(f"{path}: nothing matches {pattern}")
    return text


def prepare(args):
    match = re.fullmatch(r"(\d+)\.(\d+)", args.devkit)
    if not match:
        sys.exit("give the DevKit as <Archicad version>.<build>, for example 30.3000")
    key = (int(match[1]), int(match[2]))
    available = devkits()
    if key not in available:
        sys.exit(f"Graphisoft has no DevKit {args.devkit} for both Windows and macOS")
    patch = args.patch
    if patch is None:
        used = [int(v.split(".")[2]) for v in published() if v.startswith(f"{args.devkit}.")]
        patch = max(used, default=-1) + 1
    version = f"{args.devkit}.{patch}"

    originals = {path: path.read_text() for path in (MANIFEST, LIBRARY_MANIFEST)}
    manifest = replace(originals[MANIFEST], r'^version = "[^"]+"', f'version = "{version}"', MANIFEST)
    manifest = replace(manifest, r'(^archicad-codegen = .*version = )"=[^"]+"', rf'\g<1>"={version}"', MANIFEST)
    library = originals[LIBRARY_MANIFEST]
    for platform, url in available[key].items():
        library = replace(library, rf'^{platform} = "[^"]*"', f'{platform} = "{url}"', LIBRARY_MANIFEST)
    MANIFEST.write_text(manifest)
    LIBRARY_MANIFEST.write_text(library)
    print(f"prepared {version}")
    if args.no_verify:
        return
    try:
        verify(args)
    except BaseException:
        for path, text in originals.items():
            path.write_text(text)
        print("verification failed: manifests restored", file=sys.stderr)
        raise


def run(*command, cwd=ROOT, env=None):
    print("+", " ".join(map(str, command)), flush=True)
    subprocess.run([str(c) for c in command], cwd=cwd, env=env, check=True)


def verify(_):
    """Builds the example add-ons against the pinned DevKit, which is what catches API changes."""
    run("cargo", "test", "--workspace")
    with tempfile.TemporaryDirectory() as install:
        run("cargo", "install", "--path", "cargo-archicad", "--root", install, "--force")
        env = dict(os.environ, PATH=f"{Path(install) / 'bin'}{os.pathsep}{os.environ['PATH']}")
        env.pop("ARCHICAD_DEVKIT", None)  # the pinned DevKit must be the one tested
        command = "build-extension-macos" if sys.platform == "darwin" else "build-extension-win"
        for example in sorted((ROOT / "examples").glob("*/Cargo.toml")):
            run("cargo", command, cwd=example.parent, env=env)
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
    if not args.execute:
        upload(CRATES, "--dry-run", "--allow-dirty")
        return
    require_publishable()
    # Only what is missing, so that an interrupted upload can be run again.
    missing = [c for c in CRATES if current_version() not in published(c)]
    if not missing:
        sys.exit(f"{current_version()} is already on crates.io")
    upload(missing)


def publish_all(args):
    if args.execute:
        require_publishable()
    latest = {}
    for archicad, build in sorted(devkits()):
        latest[archicad] = build
    originals = {path: path.read_text() for path in (MANIFEST, LIBRARY_MANIFEST, ROOT / "Cargo.lock")}
    try:
        for archicad, build in sorted(latest.items()):
            devkit = f"{archicad}.{build}"
            version = f"{devkit}.{args.patch}"
            missing = [c for c in CRATES if version not in published(c)]
            if not missing:
                print(f"{version} is already on crates.io")
                continue
            prepare(argparse.Namespace(devkit=devkit, patch=args.patch, no_verify=False))
            # The manifests differ from the commit only by what prepare just wrote.
            flags = ["--allow-dirty"] if args.execute else ["--dry-run", "--allow-dirty"]
            upload(missing, *flags)
    finally:
        for path, text in originals.items():
            path.write_text(text)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(required=True)
    commands.add_parser("check").set_defaults(run=check)
    p = commands.add_parser("prepare")
    p.add_argument("devkit")
    p.add_argument("--patch", type=int)
    p.add_argument("--no-verify", action="store_true")
    p.set_defaults(run=prepare)
    commands.add_parser("verify").set_defaults(run=verify)
    p = commands.add_parser("publish")
    p.add_argument("--execute", action="store_true", help="really upload to crates.io (cannot be undone)")
    p.set_defaults(run=publish)
    p = commands.add_parser("publish-all")
    p.add_argument("--execute", action="store_true", help="really upload to crates.io (cannot be undone)")
    p.add_argument("--patch", type=int, default=0, help="raise this to release a library fix")
    p.set_defaults(run=publish_all)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
