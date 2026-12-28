# Daruma project page source

Static source for the Daruma project page at <https://daruma-releases.vercel.app/>.
The v0.3.1 release is published on GitHub Releases, and the live page shows the
0.3.1 downloads. The live page links GitHub Releases for every build, the
keyboard map visual guide `Daruma-Keyboard-Map-0.3.1.pdf`, the source archive
and `SHA256SUMS`. The top Yandex Disk button and the archive section label the
Yandex Disk mirror as an earlier 0.1.0 copy with its own `SHA256SUMS`; the
archive section labels the optional Gumroad listing as the 0.3.1 macOS DMG and
0.3.1 source archive. It does not link Catbox or bundle local release archives.
These labels and all six live language catalogs were checked on 2026-12-28
after `main` was pushed to commit `d27ccf3` and Vercel deployed the folder.

## Files

- `index.html` — page markup and links. English is the source text; `data-i18n*`
  attributes name the translation keys.
- `styles.css` — page styles, including right-to-left rules for Arabic.
- `i18n.js` — language switcher: reads `localStorage` (`daruma.site.locale`) or
  the browser languages, sets `lang`/`dir`, and swaps the text from the JSON
  file. Arabic sets `dir="rtl"`.
- `i18n/{en,ru,zh-Hans,es,fr,ar}.json` — page text and metadata per language.
- `assets/` — icon and screenshots (`1482x947` screenshots, `512x512` icon).
- `LICENSE`, `CREDITS.md` — copies of the repo root files.
- `.vercelignore` — keeps this README, env files and git metadata out of the
  deployed site.
- `.gitignore` — keeps the local `.vercel/` link and env files out of git.

## Check locally

```
python3 -m http.server 4173 --bind 127.0.0.1 -d brand/site
```

Open <http://127.0.0.1:4173/>.

## Deploy

The live site is the Vercel project `strange-loops/daruma-releases`. It is
Git-connected to `jumpasafox-kata/daruma` on the production branch `main`, with
the Root Directory set to `brand/site`. A push to `main` deploys this folder
automatically.

On 2026-12-22 the page was deployed from this folder with Vercel CLI 69.8.0.
On 2026-12-23, the first push after the Git connection made Vercel build from
the repo root (Root Directory `.`) and serve the app in place of this page. The
Root Directory was then set to `brand/site` and commit `fb5069c` was redeployed,
which restored this page and its assets. Do not set the Root Directory back to
`.`.

To redeploy the latest production deployment without a new push, run this from
the repo root:

```
bun x vercel@latest redeploy <production-deployment-url> --scope strange-loops
```

Use a URL from `bun x vercel@latest ls daruma-releases --scope strange-loops`.
Do not run `vercel deploy` inside `brand/site` while the Root Directory is
`brand/site`: the CLI reports that the Root Directory does not exist. To publish local edits, commit and push them to `main`.

On 2026-12-25 the updated mirror labels were deployed with Vercel CLI 69.4.0
from a temporary folder that matches the `brand/site` Root Directory layout
(`vercel deploy` inside `brand/site` fails with the Root Directory set to
`brand/site`). From the repo root:

```
tmp=$(mktemp -d)
mkdir -p "$tmp/brand/site"
cp -a brand/site/. "$tmp/brand/site/"
(cd "$tmp" && vercel deploy . --prod --project daruma-releases --scope strange-loops --yes)
rm -rf "$tmp"
```

That path deployed only the site files (`17` site files). The latest run created
production deployment `dpl_9sxrH9UXb26nf3MgcJ72ymsGkVzT` at
<https://daruma-releases-2md6mlo0y-strange-loops.vercel.app> and aliased
<https://daruma-releases.vercel.app>. Those site edits were later committed and
pushed to `main` on 2026-12-26 with the 0.3.0 release.

On 2026-12-26 the 0.3.0 release commits were pushed to `main` at `0e3c6c9` and
Vercel deployed this folder automatically. The live page shows Daruma 0.3.0
with 8 `v0.3.0` download links, no Catbox links, and earlier 0.1.0 labels for
the Yandex Disk (including the top button) and Gumroad mirrors. All six live
`i18n/*.json` catalogs matched the local files byte for byte, and `/README.md`,
`/.env.local` and the three old local `daruma-0.1.0-*.tar.gz` URLs returned 404
(checked 2026-12-26).

On 2026-12-27 the 0.3.1 release commits were pushed to `main` at `f9c4ffe` and
Vercel deployed this folder automatically. The live page shows Daruma 0.3.1
with 8 `v0.3.1` download links, no Catbox links, and earlier 0.1.0 labels for
the Yandex Disk (including the top button) and Gumroad mirrors. All six live
`i18n/*.json` catalogs matched the local files byte for byte, the 8 download
links answered anonymous range requests (HTTP 206), and `/README.md`,
`/.env.local` and the three old local `daruma-0.1.0-*.tar.gz` URLs returned 404
(checked 2026-12-27).

On 2026-12-28 the guide and Gumroad-label edits were pushed to `main` at
`d27ccf3` and Vercel deployed this folder automatically. The live page shows
Daruma 0.3.1 with 9 `v0.3.1` download links (including
`Daruma-Keyboard-Map-0.3.1.pdf`), the Gumroad listing labelled 0.3.1, and the
Yandex Disk mirror as earlier 0.1.0. All six live `i18n/*.json` catalogs
matched the local files byte for byte; the 9 links answered anonymous range
requests and `/README.md`, `/.env.local` and the three old local
`daruma-0.1.0-*.tar.gz` URLs returned 404 (checked 2026-12-28).

If the CLI session expires, sign in with the account that owns `strange-loops`,
then link the existing project and redeploy:

```
bun x vercel@latest login
cd brand/site
bun x vercel@latest link --yes --scope strange-loops --project daruma-releases
cd ../..
bun x vercel@latest redeploy <production-deployment-url> --scope strange-loops
```

Do not create a new project. Check that `brand/site/.vercel/project.json`
contains `"projectName": "daruma-releases"` before you deploy.

Check the live page:

```
curl -sS https://daruma-releases.vercel.app/ | grep -c 'releases/download/v0.3.1/'
curl -sS https://daruma-releases.vercel.app/ | grep -ci catbox
```

The first command must print `9` (the seven build and source files, the
keyboard map guide PDF and `SHA256SUMS`); the second must print `0`. The page in
this folder links `v0.3.1` archives; the `v0.3.1` GitHub Release is live. On
2026-12-28 the live page had 9 `v0.3.1` download links, no Catbox links, the
Gumroad listing labelled 0.3.1 and the Yandex Disk mirror labelled earlier
0.1.0 (including the top Yandex Disk button). All six live `i18n/*.json`
catalogs matched the local files. The production deployment is aligned with
`main` (commit `d27ccf3` for the site files). Also check that
`/README.md`, `/.env.local` and `/daruma-0.1.0-x86_64.tar.gz` return 404.

The old deployment also served three local archives
(`daruma-0.1.0-x86_64.tar.gz`, `daruma-0.1.0-aarch64.tar.gz` and
`daruma-0.1.0-source.tar.gz`). They are not part of this source; those URLs now
return 404. GitHub Releases carries the current 0.3.1 builds and source archive;
the Yandex Disk mirror carries earlier 0.1.0 files with its own `SHA256SUMS`.
