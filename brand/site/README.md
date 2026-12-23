# Daruma project page source

Static source for the Daruma project page at <https://daruma-releases.vercel.app/>.
The page links GitHub Releases for every build, the source archive and
`SHA256SUMS`. It lists the Yandex Disk mirror as an earlier copy with its own
`SHA256SUMS`, and the optional Gumroad listing (earlier macOS DMG and source
archive). It does not link Catbox or bundle local release archives.

## Files

- `index.html` — page markup and links.
- `styles.css` — page styles.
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

The live site is the Vercel project `strange-loops/daruma-releases` (not
Git-connected). On 2026-12-22 it was deployed from this folder with Vercel CLI
69.8.0 and matched this source. This folder is linked in `.vercel/` (ignored by
git).

To redeploy after a change:

```
cd brand/site
bun x vercel@latest deploy --prod
```

If the CLI session expires, sign in with the account that owns `strange-loops`,
then link the existing project and deploy again:

```
cd brand/site
bun x vercel@latest login
bun x vercel@latest link --yes --scope strange-loops --project daruma-releases
bun x vercel@latest deploy --prod
```

Do not create a new project. Check that `.vercel/project.json` contains
`"projectName": "daruma-releases"` before you deploy.

Check the live page:

```
curl -sS https://daruma-releases.vercel.app/ | grep -c 'releases/download/v0.1.0/'
curl -sS https://daruma-releases.vercel.app/ | grep -ci catbox
```

The first command must print `8` (the seven files and `SHA256SUMS`); the second
must print `0`. Also check that `/README.md`, `/.env.local` and
`/daruma-0.1.0-x86_64.tar.gz` return 404.

The old deployment also served three local archives
(`daruma-0.1.0-x86_64.tar.gz`, `daruma-0.1.0-aarch64.tar.gz` and
`daruma-0.1.0-source.tar.gz`). They are not part of this source; those URLs now
return 404. GitHub Releases carries the current builds and source archive; the
Yandex Disk mirror carries earlier files with its own `SHA256SUMS`.
