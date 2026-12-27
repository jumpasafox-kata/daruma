#!/usr/bin/env python3
"""Check that the release tree is complete and consistent.

    python3 scripts/check-release-tree.py [--worktree]

CI runs this in the preflight job on the tag, after a checkout with submodules.
It checks that package.json, src-tauri/tauri.conf.json, and src-tauri/Cargo.toml
agree on the version, that every build input is committed, and that local-only
paths (.env, reference folders, Gitee mirror upload files, build output) are not
tracked. With --worktree, only file existence is checked, so the list can be
tested before staging.
"""

import argparse
import json
import re
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SUBMODULE_PREFIX = "native/vendor/mi-plaits-dsp/"
REQUIRED = (
    "README.md",
    "LICENSE",
    "CREDITS.md",
    ".env.example",
    ".gitignore",
    ".gitattributes",
    ".gitmodules",
    "rust-toolchain.toml",
    "package.json",
    "bun.lock",
    "HANDOFF.md",
    ".github/workflows/release.yml",
    ".github/workflows/linux.yml",
    ".github/workflows/windows.yml",
    ".github/workflows/native-app.yml",
    "scripts/build-native-app.sh",
    "scripts/package-web.sh",
    "scripts/check-paulstretch.ts",
    "scripts/check-routing.ts",
    "scripts/keyboard-maps.ts",
    "scripts/check-keymap.ts",
    "scripts/check-scopes.ts",
    "scripts/check-spiral.ts",
    "docs/KEYBOARD.md",
    "public/keyboard-map-mac.svg",
    "public/keyboard-map-pc.svg",
    "src/miditake.ts",
    "src/paulstretch.ts",
    "src/psui.ts",
    "native-app/Cargo.toml",
    "native-app/Cargo.lock",
    "native-app/src/main.rs",
    "native-app/src/model.rs",
    "native-app/src/app/keymap.rs",
    "docs/NATIVE_APP.md",
    "docs/PAULSTRETCH.md",
    "scripts/make-source-archive.py",
    "scripts/assemble-github-release.py",
    "scripts/make-unsigned-dmg.sh",
    "scripts/sidecar.mjs",
    "scripts/build-flatpak.sh",
    "scripts/check-linux-package.sh",
    "scripts/smoke-linux-app.sh",
    "scripts/smoke-flatpak-app.sh",
    "scripts/clap-fixture.sh",
    "scripts/plugin-editor-smoke.sh",
    "brand/dist/make-dmg.sh",
    "brand/dist/DarumaVolume.icns",
    "brand/dist/quarantine-remover.applescript",
    "brand/dist/UNSIGNED-README.txt",
    "brand/dist/png/dmg-background.png",
    "brand/dist/png/dmg-background@2x.png",
    "brand/Daruma.icns",
    "brand/tools/sync-icons.sh",
    "src-tauri/Cargo.toml",
    "src-tauri/Cargo.lock",
    "src-tauri/tauri.conf.json",
    "src-tauri/tauri.windows.conf.json",
    "src-tauri/tauri.linux.conf.json",
    "src-tauri/Info.plist",
    "src-tauri/Daruma.entitlements",
    "native/Cargo.toml",
    "native/Cargo.lock",
    "native/src/main.rs",
    "native/src/ladspa.rs",
    "native/src/paulstretch.rs",
    "native/src/pulse.rs",
    "native/src/editor_linux.rs",
    "native/platform/src/x11.rs",
    "flatpak/com.roseaudio.daruma.yml",
    "flatpak/com.roseaudio.daruma.desktop",
    "flatpak/com.roseaudio.daruma.metainfo.xml",
    "native/vendor/mi-plaits-dsp/Cargo.toml",
)
FORBIDDEN_NAMES = {".env", "roto-preview.png"}
FORBIDDEN_PREFIXES = (
    "inspiration/",
    "research/",
    "native/target/",
    "native-app/target/",
    "src-tauri/target/",
    "node_modules/",
    "release-assets/",
    "brand/dist/gitee/",
)


def tracked_files() -> set[str]:
    out = subprocess.run(
        ["git", "-C", str(ROOT), "ls-files", "-z"],
        check=True,
        stdout=subprocess.PIPE,
    ).stdout
    return {p for p in out.decode("utf-8", "surrogateescape").split("\0") if p}


def cargo_version(path: Path) -> str:
    text = path.read_text(encoding="utf-8")
    match = re.search(r'^version\s*=\s*"([^"]+)"', text, re.MULTILINE)
    if not match:
        raise SystemExit(
            f"check-release-tree: no package version in {path.relative_to(ROOT)}"
        )
    return match.group(1)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--worktree",
        action="store_true",
        help="only check that files exist (before staging)",
    )
    args = parser.parse_args()

    package = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))
    version = package["version"]
    tauri = json.loads((ROOT / "src-tauri/tauri.conf.json").read_text(encoding="utf-8"))
    versions = {
        "package.json": version,
        "src-tauri/tauri.conf.json": tauri["version"],
        "src-tauri/Cargo.toml": cargo_version(ROOT / "src-tauri/Cargo.toml"),
        "native-app/Cargo.toml": cargo_version(ROOT / "native-app/Cargo.toml"),
    }
    mismatched = {name: value for name, value in versions.items() if value != version}
    if mismatched:
        raise SystemExit(
            f"check-release-tree: version mismatch with package.json ({version}): {mismatched}"
        )

    tracked = tracked_files()
    if args.worktree:
        missing = [path for path in REQUIRED if not (ROOT / path).exists()]
    else:
        missing = [
            path
            for path in REQUIRED
            if path not in tracked
            and (
                not path.startswith(SUBMODULE_PREFIX)
                or not (ROOT / path).exists()
            )
        ]
    if missing:
        raise SystemExit(
            "check-release-tree: required release files are missing or not committed:\n  "
            + "\n  ".join(missing)
        )

    if not args.worktree:
        forbidden = sorted(
            path
            for path in tracked
            if path in FORBIDDEN_NAMES
            or (path.startswith(".env.") and path != ".env.example")
            or path.startswith(FORBIDDEN_PREFIXES)
        )
        if forbidden:
            raise SystemExit(
                "check-release-tree: local-only files must not be committed:\n  "
                + "\n  ".join(forbidden)
            )

    print(
        "check-release-tree: version "
        f"{version} in package.json, tauri.conf.json, src-tauri/Cargo.toml and native-app/Cargo.toml; "
        f"{len(REQUIRED)} required paths present"
    )


if __name__ == "__main__":
    main()
