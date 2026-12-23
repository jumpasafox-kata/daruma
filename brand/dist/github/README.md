# GitHub Releases runbook

`.github/workflows/release.yml` publishes one GitHub Release when a version tag
such as `v0.1.0` is pushed. The repository must be public so anyone can download
the assets without signing in. The canonical URL, used in the launch copy, is
<https://github.com/jumpasafox-kata/daruma/releases>.

## What the workflow does

| Job | Runner | What it builds |
| --- | --- | --- |
| `preflight` | `ubuntu-24.04` | Runs `scripts/check-release-tree.py` (version consistency, required build inputs, no local-only files), then checks that the tag is `v<package.json version>`. |
| `linux` | calls `linux.yml` (`ubuntu-24.04` and `ubuntu-24.04-arm`) | `.deb` and `.flatpak` for x86_64 and aarch64, after the package checks and smoke tests. |
| `windows` | calls `windows.yml` (`windows-latest`) | NSIS installer, after the sidecar and shell tests. |
| `macos` | `macos-15` (Apple silicon) | Universal DMG for Apple silicon and Intel, built with `LAYOUT=0 bun run app:dmg:unsigned:universal`. Checks `lipo -archs` on `daruma` and `edo-host`. |
| `release` | `ubuntu-24.04` | Downloads all artifacts, runs `scripts/assemble-github-release.py`, builds `daruma-<version>-source.tar.gz`, writes `SHA256SUMS`, and publishes the release with `gh`. |

Release assets for 0.1.0:

- `Daruma-0.1.0.dmg`
- `Daruma_0.1.0_x64-setup.exe`
- `Daruma_0.1.0_amd64.deb`, `Daruma_0.1.0_arm64.deb`
- `Daruma-0.1.0-x86_64.flatpak`, `Daruma-0.1.0-aarch64.flatpak`
- `daruma-0.1.0-source.tar.gz`
- `SHA256SUMS`

The release body is `brand/dist/github/RELEASE_NOTES.md`. The workflow publishes
with `GITHUB_TOKEN` (`contents: write` on the `release` job).

Push tags do not trigger `linux.yml` or `windows.yml` directly; both workflows
listen to branches only on `push`, and expose `workflow_call` for the release
workflow. This avoids duplicate builds and a concurrency clash.

## One-time GitHub sign-in (browser)

The local `gh` login for `jumpasafox-kata` was expired on 2026-12-22 and was
refreshed with the `workflow` scope. If it expires again, sign in before
creating a repository or pushing a tag.

1. Open <https://github.com/login> in the browser and sign in to
   `jumpasafox-kata`. Complete 2FA or a passkey in the browser if GitHub asks.
2. Run this in the terminal when ready:

   ```sh
   gh auth login --hostname github.com --git-protocol https --web --scopes workflow
   ```

   `gh` shows a one-time code and opens <https://github.com/login/device> in
   the browser. Enter the code there and click **Authorize GitHub CLI**. On the
   consent page, approve the **workflow** permission as well. The default login
   has only `repo`, `read:org`, and `gist`; the `workflow` scope is required
   because the first push adds `.github/workflows/*.yml`. Do not paste the
   code, password, or token into chat.
3. If GitHub asks for organization access, skip it. This account publishes
   under `jumpasafox-kata`. If `gh` already has a login without the scope, run
   `gh auth refresh --hostname github.com --scopes workflow` instead.
4. Wait for the terminal to say `Logged in as <username>`, then run
   `gh auth status`. It must not say the token is invalid. The repository can
   then be created and the release pushed.

## Repository and first release

The public repository is `jumpasafox-kata/daruma`. The signed-in account is not a
member of the `StrangeLoopsAudio` organization, so the release uses the personal
account fallback. The launch copy
lives in `README.md`, `brand/social/`, `brand/dist/gumroad/`, and the local
`brand/dist/gitee/` files. It uses
`https://github.com/jumpasafox-kata/daruma/releases`. If the repository lands
under a different owner, update those links before launch.

Release status: the 0.1.0 GitHub Release is live and all assets were checked
without login. The Gumroad listing is published. The Gitee mirror stays private
until the Gitee account binds a phone number; do not link it until the
repository is public and the files download without login. The project page at
<https://daruma-releases.vercel.app/> is deployed from `brand/site/` and links
GitHub Releases for all builds and source, the earlier Yandex Disk mirror and
the optional Gumroad listing. It has no old Catbox links. The mirror inventory
and the Africa-friendly mirror plan (Bunny.net Johannesburg or Cloudflare R2,
neither live yet) are in `brand/dist/MIRRORS.md`.

1. Commit the full release tree first. The tag commit must contain the
   workflows, root `README.md`, `LICENSE`, `CREDITS.md`, and the Linux/Windows
   source that is currently untracked. `.gitignore` keeps `.env`, release
   binaries, `target/`, `node_modules/`, `brand/dist/gitee/` and
   `roto-preview.png` out of git. Stage, check, then commit:

   ```sh
   git add -A
   python3 scripts/check-release-tree.py
   git status --short
   git commit -m "Prepare Daruma 0.1.0 release"
   ```

   `check-release-tree.py` fails if a required build input is not staged or if
   a local-only file is staged. Use `git ls-files brand/dist/gitee` and
   `git ls-files roto-preview.png` only to confirm they are absent.
2. Create the public repository and push the branch:

   ```sh
   gh repo create jumpasafox-kata/daruma --public --source=. --remote=origin --push
   ```

   The release uses the personal account because `jumpasafox-kata` is not a
   member of the `StrangeLoopsAudio` organization.

3. Tag and push the release:

   ```sh
   git tag -a v0.1.0 -m "Daruma 0.1.0"
   git push origin v0.1.0
   ```

4. Watch the run and check the release:

   ```sh
   gh run list --workflow Release --limit 5
   gh run watch
   gh release view v0.1.0
   ```

## Verify without login

Open the public repository in a private browser window and check:

1. The release page lists every asset above and the release notes.
2. Every asset downloads without a GitHub login.
3. `SHA256SUMS` matches the downloaded files:
   `shasum -a 256 -c SHA256SUMS` on macOS, or `sha256sum -c SHA256SUMS` on Linux.
4. The source archive opens and contains `LICENSE`, `CREDITS.md`, and
   `native/vendor/mi-plaits-dsp/Cargo.toml`.

The launch copy names GitHub Releases as the place for all builds, with Gumroad
as a published listing for the macOS DMG and source archive and Gitee as a
private China mirror without Windows. Do not post or link the launch copy until the workflow succeeds and
every asset downloads without login. Do not link Gitee until the account binds
a phone number and the mirror is public. The project page at
<https://daruma-releases.vercel.app/> is deployed from `brand/site/` through
the Vercel project `strange-loops/daruma-releases`, which is Git-connected to
`jumpasafox-kata/daruma` (production branch `main`, Root Directory
`brand/site`). See `brand/site/README.md` for redeploy steps.

## Re-running and fixing failures

- Push the same tag again only after deleting the remote tag; otherwise re-run
  the failed workflow from the Actions tab or with `gh run rerun <run-id>`.
- The publish step is idempotent: if the release already exists, it uploads
  with `--clobber` and edits the title and notes.
- If `gh release create` fails with HTTP 403, check that the repository or
  organization allows `GITHUB_TOKEN` to write contents under
  **Settings → Actions → General → Workflow permissions**.
- If the macOS build fails because a Rust target is missing, check the
  **Install Rust 1.92.0** and **Install stable Rust for the sidecar cross build**
  steps. `scripts/sidecar.mjs` uses the `stable` toolchain, while
  `rust-toolchain.toml` pins 1.92.0 for the Tauri build.

## Local checks

```sh
python3 -m py_compile scripts/make-source-archive.py scripts/assemble-github-release.py scripts/check-release-tree.py
python3 scripts/check-release-tree.py --worktree
python3 scripts/make-source-archive.py /tmp/daruma-test-source.tar.gz HEAD
python3 scripts/assemble-github-release.py DOWNLOAD_DIR /tmp/daruma-upload
```

Run `python3 scripts/check-release-tree.py` without `--worktree` after staging
the release tree. The local source archive from `HEAD` contains `README.md`,
`LICENSE`, and `CREDITS.md` only after the release tree is committed.

`assemble-github-release.py` expects one `.dmg`, one Windows installer named
`Daruma_0.1.0_x64-setup.exe`, two `.deb`, and two `.flatpak` files in its
downloads folder; it builds the source archive and `SHA256SUMS`. The real Windows
installer can only be built on Windows or in the GitHub workflow.
