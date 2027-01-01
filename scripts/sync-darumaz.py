#!/usr/bin/env python3
"""Sync the canonical Daruma B-type code to the jumpasafox-kata/darumaz mirror.

The one home of Daruma B-type's Blood code is blood/ in the main Daruma repository,
and the native edo-host source is native/. This script copies blood/, native/,
the red brand icons, the shared installer and host build script, the example
project and the mirror docs into a checkout of the public mirror. The mirror
builds edo-host from source and does not commit a prebuilt host binary. Use
--check to fail when the mirror differs from the canonical source. Use --push
to commit and push the synced mirror after the files are written.
"""

from __future__ import annotations

import argparse
import os
import stat
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REMOTE_URL = "https://github.com/jumpasafox-kata/darumaz.git"
TEMPLATES = ROOT / "packaging" / "darumaz"
SKIP_PARTS = {".git", ".blood", "__pycache__"}
NATIVE_SKIP_PARTS = {".git", "target", "__pycache__"}
IGNORED_BUILD_OUTPUTS = {"darumaz", "darumaz-cli"}


def fail(message: str) -> "NoReturn":
    print(f"sync-darumaz: {message}", file=sys.stderr)
    raise SystemExit(1)


def run_git(target: Path, *args: str, capture: bool = False) -> str:
    result = subprocess.run(
        ["git", "-C", str(target), *args],
        check=True,
        text=True,
        stdout=subprocess.PIPE if capture else None,
    )
    return result.stdout.strip() if capture and result.stdout else ""


def canonical_files() -> dict[str, tuple[bytes, int]]:
    """Return every mirror path, its expected bytes and its permission bits."""
    expected: dict[str, tuple[bytes, int]] = {}

    def add(rel: str, path: Path, mode: int | None = None) -> None:
        if not path.is_file():
            fail(f"canonical source is missing: {path}")
        expected[rel] = (
            path.read_bytes(),
            stat.S_IMODE(path.stat().st_mode) if mode is None else mode,
        )

    blood = ROOT / "blood"
    if not (blood / "package.blood").is_file():
        fail(f"canonical Blood package is missing: {blood / 'package.blood'}")
    for path in sorted(blood.rglob("*")):
        rel = path.relative_to(blood)
        if any(part in SKIP_PARTS for part in rel.parts):
            continue
        if path.name == ".DS_Store" or not path.is_file():
            continue
        add(f"blood/{rel.as_posix()}", path)

    native = ROOT / "native"
    if not (native / "Cargo.toml").is_file():
        fail(f"native host source is missing: {native / 'Cargo.toml'}")
    vendor_manifest = native / "vendor" / "mi-plaits-dsp" / "Cargo.toml"
    if not vendor_manifest.is_file():
        fail(
            f"native vendor source is missing: {vendor_manifest}\n"
            "run: git submodule update --init --recursive"
        )
    for path in sorted(native.rglob("*")):
        rel = path.relative_to(native)
        if any(part in NATIVE_SKIP_PARTS for part in rel.parts):
            continue
        if path.name == ".DS_Store" or not path.is_file():
            continue
        if (
            len(rel.parts) >= 3
            and rel.parts[:2] == ("vendor", "mi-plaits-dsp")
            and rel.parts[2] in {"tests", "examples", ".github"}
        ):
            continue
        add(f"native/{rel.as_posix()}", path)

    add("assets/Darumaz.icns", ROOT / "brand" / "Darumaz.icns")
    add("assets/Darumaz.ico", ROOT / "brand" / "Darumaz.ico")

    add("LICENSE", ROOT / "LICENSE")
    add("README.md", TEMPLATES / "README.md", 0o644)
    add("AGENTS.md", TEMPLATES / "AGENTS.md", 0o644)
    add(".gitignore", TEMPLATES / ".gitignore", 0o644)
    add("install.sh", ROOT / "scripts" / "install-blood-app.sh", 0o755)
    add("build-edo-host.sh", ROOT / "scripts" / "build-edo-host.sh", 0o755)

    examples = TEMPLATES / "examples"
    if examples.is_dir():
        for path in sorted(examples.rglob("*")):
            if path.is_file() and path.name != ".DS_Store":
                add(f"examples/{path.relative_to(examples).as_posix()}", path, 0o644)

    return expected


def ignored_mirror_path(rel: str) -> bool:
    parts = Path(rel).parts
    if any(part in {".git", ".DS_Store"} for part in parts):
        return True
    if parts and parts[0] == "blood" and ".blood" in parts[1:]:
        return True
    if len(parts) >= 2 and parts[0] == "native" and parts[1] == "target":
        return True
    if rel in IGNORED_BUILD_OUTPUTS:
        return True
    if rel.endswith(".wav"):
        return True
    return False


def mirror_files(target: Path) -> dict[str, Path]:
    found: dict[str, Path] = {}
    for path in sorted(target.rglob("*")):
        if not path.is_file():
            continue
        rel = path.relative_to(target).as_posix()
        if ignored_mirror_path(rel):
            continue
        found[rel] = path
    return found


def has_exec_bit(path: Path) -> bool:
    return bool(path.stat().st_mode & 0o111)


def differences(
    target: Path, expected: dict[str, tuple[bytes, int]]
) -> tuple[list[tuple[str, str]], dict[str, Path]]:
    actual = mirror_files(target)
    issues: list[tuple[str, str]] = []
    for rel in sorted(expected):
        data, mode = expected[rel]
        path = target / rel
        if rel not in actual:
            issues.append(("missing", rel))
            continue
        if path.read_bytes() != data:
            issues.append(("changed", rel))
            continue
        if has_exec_bit(path) != bool(mode & 0o111):
            issues.append(("mode", rel))
    for rel in sorted(actual):
        if rel not in expected:
            issues.append(("extra", rel))
    return issues, actual


def check_target(target: Path) -> None:
    if not target.is_dir():
        fail(
            f"mirror checkout not found: {target}\n"
            f"clone it once with: git clone {REMOTE_URL} {target}"
        )
    if not (target / ".git").exists():
        fail(f"{target} is not a git checkout of {REMOTE_URL}")
    try:
        origin = run_git(target, "remote", "get-url", "origin", capture=True)
    except subprocess.CalledProcessError:
        fail(f"{target} has no origin remote")
    if "darumaz" not in origin:
        fail(f"{target} origin is {origin!r}, not the darumaz mirror")


def sync(target: Path, expected: dict[str, tuple[bytes, int]]) -> int:
    issues, actual = differences(target, expected)
    changed = 0
    removed = 0
    for kind, rel in issues:
        path = target / rel
        if kind == "extra":
            path.unlink()
            removed += 1
            continue
        data, mode = expected[rel]
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        os.chmod(path, mode)
        changed += 1

    # Remove empty directories left behind by deleted extras, never .git.
    for directory in sorted(
        (p for p in target.rglob("*") if p.is_dir()), reverse=True
    ):
        rel = directory.relative_to(target)
        if any(part in {".git", ".blood"} for part in rel.parts):
            continue
        try:
            directory.rmdir()
        except OSError:
            pass

    print(f"synced {changed} file(s), removed {removed} file(s) in {target}")
    return changed + removed


def push_mirror(target: Path) -> None:
    try:
        run_git(target, "add", "-A")
        staged = subprocess.run(
            ["git", "-C", str(target), "diff", "--cached", "--quiet"],
            text=True,
        )
        if staged.returncode == 0:
            print("mirror already matches; nothing to commit")
            return
        run_git(target, "commit", "-m", "Sync Daruma B-type from the Daruma main repository")
        run_git(target, "push", "origin", "HEAD")
    except subprocess.CalledProcessError as exc:
        fail(f"git command failed: {' '.join(str(part) for part in exc.cmd)}")
    print("pushed mirror")


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Sync Daruma B-type's Blood code to the jumpasafox-kata/darumaz mirror."
    )
    parser.add_argument(
        "target",
        nargs="?",
        help="path to the darumaz mirror checkout (default: $DARUMAZ_REPO or ../darumaz)",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="check for drift without changing the mirror",
    )
    parser.add_argument(
        "--push",
        action="store_true",
        help="commit and push the mirror after syncing",
    )
    args = parser.parse_args()
    if args.check and args.push:
        fail("--check and --push cannot be used together")

    raw_target = args.target or os.environ.get("DARUMAZ_REPO") or str(ROOT.parent / "darumaz")
    target = Path(raw_target).expanduser().resolve()
    check_target(target)
    expected = canonical_files()

    if args.check:
        issues, _ = differences(target, expected)
        if issues:
            for kind, rel in issues:
                print(f"{kind}: {rel}")
            print(
                f"darumaz mirror is out of date ({len(issues)} difference(s)); "
                f"run: python3 scripts/sync-darumaz.py {target}"
            )
            return 1
        print(f"darumaz mirror matches the canonical source: {target}")
        return 0

    sync(target, expected)
    if args.push:
        push_mirror(target)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
