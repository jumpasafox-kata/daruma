#!/usr/bin/env python3
"""Assemble downloaded workflow artifacts for one GitHub Release.

    python3 scripts/assemble-github-release.py DOWNLOAD_DIR UPLOAD_DIR

DOWNLOAD_DIR is the folder filled by actions/download-artifact. Platform
artifacts keep their job-relative paths, so this script collects the files by
type into UPLOAD_DIR, adds the keyboard map guide PDF from brand/dist/github/
when present, checks the expected asset names, builds the source tar.gz, and
writes SHA256SUMS. Run it from a checkout of the release tag.
"""

import hashlib
import json
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def main() -> None:
    if len(sys.argv) != 3:
        raise SystemExit("usage: assemble-github-release.py DOWNLOAD_DIR UPLOAD_DIR")
    src = Path(sys.argv[1])
    out = Path(sys.argv[2])
    if not src.is_dir():
        raise SystemExit(f"missing download directory: {src}")
    version = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))["version"]

    out.mkdir(parents=True, exist_ok=True)
    copied = {}
    suffixes = (".dmg", ".deb", ".flatpak", ".exe")
    for path in sorted(src.rglob("*")):
        if not path.is_file():
            continue
        native_name = path.name.startswith(("daruma-native-", "daruma-web-"))
        suffix_ok = path.suffix in suffixes or (
            native_name and path.name.endswith((".tar.gz", ".zip"))
        )
        if not suffix_ok:
            continue
        # GitHub replaces spaces in uploaded asset names with dots. Match that
        # here so SHA256SUMS names every file exactly as the release serves it.
        asset_name = path.name.replace(" ", ".")
        dest = out / asset_name
        if dest.exists():
            raise SystemExit(f"duplicate release file: {asset_name}")
        shutil.copy2(path, dest)
        copied[asset_name] = path

    guide = ROOT / "brand" / "dist" / "github" / f"Daruma-Keyboard-Map-{version}.pdf"
    if guide.is_file():
        shutil.copy2(guide, out / guide.name)
        copied[guide.name] = guide

    expected = (
        f"Daruma-{version}.dmg",
        f"Daruma-{version}-x86_64.flatpak",
        f"Daruma-{version}-aarch64.flatpak",
        f"daruma-native-{version}-macos-arm64.tar.gz",
        f"daruma-native-{version}-linux-x86_64.tar.gz",
        f"daruma-native-{version}-windows-x86_64.zip",
        f"daruma-web-{version}.tar.gz",
    )
    for name in expected:
        if name not in copied:
            raise SystemExit(f"missing expected release file: {name}")
    for arch in ("amd64", "arm64"):
        if not any(name.lower().endswith(f"_{version}_{arch}.deb") for name in copied):
            raise SystemExit(f"missing expected {arch} Debian package for {version}")
    exes = sorted(name for name in copied if name.endswith(".exe"))
    if len(exes) != 1:
        raise SystemExit(
            f"expected one Windows installer in {out}, found {len(exes)}: {exes}"
        )
    if "tauri" not in exes[0].lower():
        raise SystemExit(f"Windows installer does not name Daruma Tauri: {exes[0]}")

    source = out / f"daruma-{version}-source.tar.gz"
    subprocess.run(
        [sys.executable, str(ROOT / "scripts" / "make-source-archive.py"), str(source)],
        check=True,
    )

    checksum_files = sorted(
        (p for p in out.iterdir() if p.is_file() and p.name != "SHA256SUMS"),
        key=lambda p: p.name,
    )
    lines = [f"{sha256(path)}  {path.name}\n" for path in checksum_files]
    (out / "SHA256SUMS").write_text("".join(lines), encoding="utf-8")
    for line in lines:
        print(line, end="")
    print(f"release files ready in {out} ({len(checksum_files) + 1} files)")


if __name__ == "__main__":
    main()
