# Daruma project page source

Static source for the Daruma project page at <https://daruma-releases.vercel.app/>.
The page links GitHub Releases for every build, the source archive and
`SHA256SUMS`. It lists the Yandex Disk mirror as an earlier copy with its own
`SHA256SUMS`, and the optional Gumroad listing (earlier macOS DMG and source
archive). It does not link Catbox or bundle local release archives.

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
`brand/site`: the CLI reports that the Root Directory does not exist. To publish
local edits, commit and push them to `main`.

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
curl -sS https://daruma-releases.vercel.app/ | grep -c 'releases/download/v0.2.0/'
curl -sS https://daruma-releases.vercel.app/ | grep -ci catbox
```

The first command must print `8` (the seven files and `SHA256SUMS`); the second
must print `0`. The page in this folder links `v0.2.0` archives; those links
return 404 until the `v0.2.0` GitHub Release exists. Also check that `/README.md`, `/.env.local` and
`/daruma-0.1.0-x86_64.tar.gz` return 404.

The old deployment also served three local archives
(`daruma-0.1.0-x86_64.tar.gz`, `daruma-0.1.0-aarch64.tar.gz` and
`daruma-0.1.0-source.tar.gz`). They are not part of this source; those URLs now
return 404. GitHub Releases carries the current builds and source archive; the
Yandex Disk mirror carries earlier files with its own `SHA256SUMS`.
