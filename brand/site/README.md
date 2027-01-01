# Daruma project page source

Static source for the Daruma project page at <https://daruma-releases.vercel.app/>.
The v0.5.0 release (Daruma Trifecta 0.5.0) is published on GitHub Releases, and
the live page shows the 0.5.0 downloads, the Daruma Tauri-is-most-complete note,
the disclaimer that Daruma Rusty (Rust) and Daruma B-type (Blood) are
experimental experiments, and links to all three source repositories, the
hosted web app, GitHub Releases, the optional Gumroad listing (0.5.0 macOS DMG
for Daruma Tauri and 0.5.0 source archive), the itch.io page (10 files: Daruma
Tauri and Daruma Rusty builds and SHA256SUMS) and the earlier 0.1.0 Yandex Disk
mirror. It does not link a 0.5.0 keyboard map PDF (that guide is not in the
0.5.0 release), does not link Catbox, and does not bundle local release
archives. All six language catalogs are checked with the page checks below.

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

The hosted web app is a separate Vercel project, `strange-loops/daruma-web-app`,
at <https://daruma-web-app.vercel.app/>. It is Git-connected to the same
repository and `main` branch, with Root Directory `.`, framework Vite, install
command `bun install`, build command `bun run build` and Output Directory
`dist`. A push to `main` also deploys the web app automatically. To deploy the
web app from this repo root without a push:

```
vercel deploy . --prod --project daruma-web-app --scope strange-loops --yes
```

Do not set the `daruma-releases` Root Directory to `.`: on 2026-12-23 that made
Vercel serve the app in place of the page. That mistake was fixed by setting
Root Directory back to `brand/site` and redeploying `fb5069c`. The two projects
are separate: `daruma-releases` serves only `brand/site`, and `daruma-web-app`
builds the web app from the repo root. The hosted web app is the static HTML
interface; audio playback needs a local `edo-host` on port 8766 or 8767.

On 2026-12-22 the page was deployed from this folder with Vercel CLI 69.8.0.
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
Vercel deployed this folder automatically. On 2026-12-27 `main` was pushed to
`f9c4ffe` for 0.3.1 and Vercel deployed this folder automatically. On
2026-12-28 `main` was pushed to `d27ccf3` with the 0.3.1 guide and Gumroad
labels and Vercel deployed this folder automatically.

On 2027-01-01 the page was updated from 0.3.1 to Daruma Trifecta 0.5.0. Commit
`006cc87` was pushed to `main`; Vercel deployed
`daruma-releases-3qwfd1wk9-strange-loops.vercel.app` (6s) and
`daruma-web-of06yiw5l-strange-loops.vercel.app` (17s), both Ready and aliased to
<https://daruma-releases.vercel.app/> and
<https://daruma-web-app.vercel.app/>. The web app was first deployed on
2027-01-01 from the repo root with Vercel CLI 69.8.0
(`daruma-web-1dtokhrvm-strange-loops.vercel.app`). Live checks that day: 12
`v0.5.0` download links, no 0.3.1 mentions, no Catbox links, no PDF guide link;
all 12 assets answered anonymous range requests (HTTP 206); all six live
`i18n/*.json` catalogs matched the local files byte for byte; `/README.md`,
`/.env.local` and `/daruma-0.1.0-x86_64.tar.gz` returned 404; the hosted web
app loaded its HTML, JS, CSS, fonts and images and connected to the local
`edo-host` (214 plugins found).

On 2027-01-01 the itch.io page link was added to the page copy, metadata and
mirror cards in all six language catalogs. Vercel CLI deployments
`daruma-releases-rcmr6fl0q-strange-loops.vercel.app` and
`daruma-releases-fsyitrc15-strange-loops.vercel.app` were Ready in 7s and
aliased to <https://daruma-releases.vercel.app/>. Live checks: HTTP 200, two
itch.io links, 12 `v0.5.0` download links, an itch.io meta description, and all
six live `i18n/*.json` catalogs matched local byte for byte.

To redeploy the latest production deployment without a new push:

```
bun x vercel@latest redeploy <production-deployment-url> --scope strange-loops
```

Use a URL from `bun x vercel@latest ls daruma-releases --scope strange-loops` or
`bun x vercel@latest ls daruma-web-app --scope strange-loops`.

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
curl -sS https://daruma-releases.vercel.app/ | grep -c 'releases/download/v0.5.0/'
curl -sS https://daruma-releases.vercel.app/ | grep -ci catbox
curl -sS https://daruma-web-app.vercel.app/ | grep -c '<title>Daruma Tauri'
curl -sS https://daruma-releases.vercel.app/ | grep -c 'catattakprotonme.itch.io/daruma'
```

The first command must print `12` (the ten build and web archives, the source
archive and `SHA256SUMS`; the 0.5.0 release has no PDF guide); the second must
print `0`; the third must print `1`; the fourth must print `2`. The page in this folder links `v0.5.0`
archives, the `v0.5.0` GitHub Release is live, and Gumroad carries the 0.5.0
macOS DMG (Daruma Tauri) and 0.5.0 source archive. All six live `i18n/*.json`
catalogs must match the local files byte for byte. Also check that
`/README.md`, `/.env.local` and `/daruma-0.1.0-x86_64.tar.gz` return 404. The
old deployment used to serve three local archives
(`daruma-0.1.0-x86_64.tar.gz`, `daruma-0.1.0-aarch64.tar.gz` and
`daruma-0.1.0-source.tar.gz`); those URLs return 404.

The hosted web app uses the static Vite build from this repo root. `bun run
build` runs the full checks and writes `dist/`; the project then serves
`dist/index.html`, `dist/assets/` and `dist/fonts/`. Browser audio needs a local
`edo-host` on port 8766 or 8767; the UI, project editing and saving work without
it.
