#!/usr/bin/env python3
"""Build the source tarball attached to a GitHub release.

    python3 scripts/make-source-archive.py [OUT] [TREEISH]

Uses `git archive` for the superproject and for the checked-out submodule
`native/vendor/mi-plaits-dsp`. The archive is clean: no `.git`, no build
output, no local secrets and no reference folders. The default output is
`brand/dist/github/daruma-<version>-source.tar.gz`; TREEISH defaults to HEAD.
Run this on the release tag in CI, after `actions/checkout` with submodules.
"""

import gzip
import json
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SUBMODULE = Path("native/vendor/mi-plaits-dsp")


def git(repo: Path, *args: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        ["git", "-C", str(repo), *args],
        check=True,
        stdout=subprocess.PIPE,
    )


def archive_into(repo: Path, treeish: str, dest: Path) -> None:
    p1 = subprocess.Popen(
        ["git", "-C", str(repo), "archive", "--format=tar", treeish],
        stdout=subprocess.PIPE,
    )
    p2 = subprocess.Popen(
        ["tar", "-xf", "-", "-C", str(dest)],
        stdin=p1.stdout,
    )
    assert p1.stdout is not None
    p1.stdout.close()
    rc2 = p2.wait()
    rc1 = p1.wait()
    if rc1 or rc2:
        raise SystemExit(f"git archive/tar failed for {repo} ({rc1}, {rc2})")


def main() -> None:
    version = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))["version"]
    out = (
        Path(sys.argv[1])
        if len(sys.argv) > 1
        else ROOT / "brand" / "dist" / "github" / f"daruma-{version}-source.tar.gz"
    )
    treeish = sys.argv[2] if len(sys.argv) > 2 else "HEAD"
    if not out.is_absolute():
        out = (Path.cwd() / out).resolve()

    try:
        stamp = int(git(ROOT, "log", "-1", "--format=%ct", treeish).stdout.decode().strip())
    except Exception:
        stamp = 0

    sub = ROOT / SUBMODULE
    try:
        git(sub, "rev-parse", "--git-dir")
    except (subprocess.CalledProcessError, FileNotFoundError):
        raise SystemExit(
            f"{SUBMODULE} is not checked out; run: git submodule update --init --recursive"
        )

    with tempfile.TemporaryDirectory() as td:
        stage = Path(td)
        archive_into(ROOT, treeish, stage)
        target = stage / SUBMODULE
        if target.is_symlink() or target.is_file():
            target.unlink()
        elif target.is_dir():
            shutil.rmtree(target)
        target.mkdir(parents=True, exist_ok=True)
        archive_into(sub, "HEAD", target)

        entries = sorted(
            stage.rglob("*"),
            key=lambda p: p.relative_to(stage).as_posix(),
        )
        prefix = f"daruma-{version}"
        out.parent.mkdir(parents=True, exist_ok=True)
        count = 0
        with out.open("wb") as raw:
            with gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0, compresslevel=9) as gz:
                with tarfile.open(fileobj=gz, mode="w", format=tarfile.PAX_FORMAT) as tar:
                    root_info = tarfile.TarInfo(prefix)
                    root_info.type = tarfile.DIRTYPE
                    root_info.mode = 0o755
                    root_info.mtime = stamp
                    tar.addfile(root_info)
                    for path in entries:
                        rel = path.relative_to(stage).as_posix()
                        info = tar.gettarinfo(str(path), f"{prefix}/{rel}")
                        info.uid = 0
                        info.gid = 0
                        info.uname = ""
                        info.gname = ""
                        info.mtime = stamp
                        info.pax_headers = {}
                        if info.isfile():
                            with path.open("rb") as fh:
                                tar.addfile(info, fh)
                            count += 1
                        else:
                            tar.addfile(info)
        print(f"wrote {out} ({count} files, {out.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
