# Languages and locales — Daruma 0.2.0

Companion to [README.md](README.md) and [calendar-and-posts.md](calendar-and-posts.md).
Run this audit again before any release that claims a new language.

## What exists now (checked 2026-12-23)

| Surface | Current state |
| --- | --- |
| App interface | **Six interface languages (draft translations):** English, Russian, Simplified Chinese (`zh-Hans`), Spanish, French and Arabic (right-to-left). Preferences → Language stores `daruma.locale`; with no saved choice the app follows the system language. Source: `src/i18n.ts` and `src/locales/`. Interface chrome, the native desktop menu (rebuilt in the chosen language through `set_menu_locale`), the Help sheet (58 translated HTML blocks) and the Guide tutorial steps: the Workflow/Guide manual prose and canvas labels stay English. Native review pending. |
| App note names | **21 notation views**, not UI languages: Names, Glyphs, Hex, I Ching, Maqam, Arabic, Farsi, Russian, Chinese, Japanese, Korean, French, Spanish, Inuktitut, Runic, Ogham, Old Hungarian, Coptic, Gothic, Sargam, Jianpu. They change note labels only. French uses fixed-do (`Do Ré Mi Fa Sol La Si`, sharp = `dièse`) and works for France and francophone Africa; no separate note-name table is needed for African French. |
| Manual (`docs/MANUAL.md`) | English only. |
| Project page (`brand/site/`) | **Six languages (draft):** English, Russian, Simplified Chinese (`zh-Hans`), Spanish, French and Arabic, with a language switcher; Arabic lays out right to left. |
| Gumroad and itch copy | English only. |
| Tutorial videos | English on-screen captions only. |
| Social kit bios | English, Spanish, Brazilian Portuguese, Portuguese (Portugal), Japanese, Simplified Chinese, German, French (France, West/Central Africa example, Maghreb example), plus draft Arabic, Kiswahili and Afrikaans bios. No human review of the drafts yet. |
| Social captions and calendar | The 0.2.0 kit in `language-update.md` has announcement copy in six languages, localized short posts, separate Discord and Telegram copy, and a RedNote post and shot list (drafts, native review pending). `calendar-and-posts.md` holds the 0.1.0 launch copy plus draft localized launch captions for the French variants, Spanish, Portuguese (Portugal), Arabic, Kiswahili and Afrikaans. Nothing posted yet. |

**Answer: partly.** The app UI switches between English, Russian, Simplified
Chinese, Spanish, French and Arabic (draft interface translations; the Workflow
manual prose, `docs/MANUAL.md` and canvas labels stay English; the native
desktop menu, the Help sheet and the Guide tutorial steps follow the chosen
language). The 0.2.0 kit covers the six interface languages for announcement
copy, short posts, Discord, Telegram and RedNote. The social kit has partial
language coverage beyond those: bios and draft launch captions exist for the
priority locales below, but no single "all languages" set can ship at once.
The tiers below set a realistic order.

## Locale rules

1. **Tag every string with a BCP 47 locale.** Use `fr-FR`, `fr-SN`, `fr-CI`,
   `fr-CM`, `fr-CD`, `fr-MA`, `fr-DZ`, `fr-TN`; `pt-BR`, `pt-PT`, `pt-AO`,
   `pt-MZ`; `es-ES`, `es-419`; `zh-Hans` (and `zh-Hant` if Traditional Chinese
   is added); `ar` for Modern Standard Arabic; `sw-KE`/`sw-TZ`; `ha-NG`;
   `yo-NG`; `am-ET`; `zu-ZA`; `af-ZA`.
2. **"African French" is a family, not one locale.** Use a country tag for each
   audience: Senegal `fr-SN`, Côte d'Ivoire `fr-CI`, Cameroon `fr-CM`, DR Congo
   `fr-CD`; Morocco `fr-MA`, Algeria `fr-DZ`, Tunisia `fr-TN`. IANA has broad
   region tags (`fr-002` Africa, `fr-011` Western Africa, `fr-017` Middle
   Africa, `fr-015` Northern Africa), but they mark a region, not a dialect.
   The same rule applies to Portuguese in Africa: do not write one "African
   Portuguese" caption for Angola and Mozambique.
3. **Differences are mostly vocabulary, references and code-switching.** Do not
   invent a rule that "open source" is European and "logiciel libre" is
   African; both are used. France and francophone Africa share standard French,
   while local usage includes Ivorian nouchi, Cameroonian camfranglais, and
   Arabic/Darija and Amazigh contact in the Maghreb. Use plain French that
   travels, then change examples and wording with a local reviewer.
4. **Music examples belong to the market.** Afrobeats and highlife fit West
   Africa, amapiano fits South Africa, gnawa fits Morocco. Chaâbi in Algeria
   and Morocco are different traditions; do not mix them. Use regional clips to
   show relevance instead of forcing slang into a short factual post.
5. **Keep one global account per platform.** Localize the bio, captions,
   subtitles and pinned replies. Add a separate regional account only with a
   local partner who can post in that language each week.
6. **Mark drafts.** Machine translation is a first draft only. A native or
   local speaker must review before posting. Never claim the app UI is
   translated when only the caption is.

## Language priority

| Tier | Locales | Where to use | Status in this kit |
| --- | --- | --- | --- |
| 1 — launch | `en`, `fr-FR`, one chosen African French locale (`fr-SN`, `fr-CI`, `fr-CM` or `fr-CD`), `es-419`, `pt-BR`, `ja`, `zh-Hans` | Bios, launch posts, clip captions, subtitles | English complete; bios for `fr-FR`, `fr-SN`, `es`, `pt-BR`, `ja` and `zh-Hans`; launch captions for `fr-FR`, `fr-SN` example and `es` |
| 1b — add in first month | `fr-MA`/`fr-DZ`/`fr-TN`, `pt-PT`, `de` | Captions and replies on the global accounts | `fr-MA` and `pt-PT` bios and launch captions; `de` bio |
| 2 — after 4–8 weeks | `ar` (MSA), `sw`, `ha`, `yo`, `am`, `zu`, `af`, `ko`, `hi`, `id`, `tr`, `uk`, `ru` | Captions and subtitles with local reviewers; select regional platforms | Draft `ar`, `sw` and `af` bios and launch captions; others not started |
| 3 — on demand | other languages with a volunteer or local partner | Full posts, subtitles, help replies | Not started |

Do not start a new language with only a machine-translated bio. Start with two
or three short clips, check replies, then add the language to the profile bio.

## Bios

These fit Instagram (150) and X (160) limits. Arabic, Kiswahili, Afrikaans
and the two African French variants are drafts: have a native or local speaker
check them before posting.

| Locale | Bio | Chars | Notes |
| --- | --- | ---: | --- |
| `fr-FR` | Séquenceur tracker microtonal libre et open source. Accord dans n'importe quel EDO. macOS, Windows et Linux. GPL-3.0. | 117 | France; replaces the old generic French bio. |
| `fr-SN` (West/Central Africa example) | Séquenceur tracker microtonal gratuit et libre. Accord dans tous les EDO. macOS, Windows et Linux. GPL-3.0. | 107 | Example for Senegal; adapt for `fr-CI`, `fr-CM`, `fr-CD`. Ask a local reviewer about "gratuit et libre" vs "libre et open source". |
| `fr-MA` (Maghreb example) | Séquenceur tracker microtonal gratuit et libre. Accord dans tous les EDO, avec modes maqam et gammes Scala. macOS, Windows et Linux. GPL-3.0. | 141 | Example for Morocco; adapt for `fr-DZ`, `fr-TN`. Mention maqam here; keep local music examples in the captions. |
| `ar` (Modern Standard Arabic) | تراكر ميكروتوني مجاني ومفتوح المصدر. اضبط النغمة بأي EDO، مع المقامات وسلالم Scala. macOS وWindows وLinux. GPL-3.0. | 115 | Draft; native review needed. Use `ar-EG` or `ar-MA` only for reviewed dialect captions. |
| `sw` (Kiswahili) | Tracker ya muziki wa microtonal, bure na chanzo huria. Tumia EDO yoyote. macOS, Windows na Linux. GPL-3.0. | 106 | Draft; native review needed. |
| `af-ZA` (Afrikaans) | Gratis oopbron-mikrotoniese tracker-sequencer. Stem in enige EDO. macOS, Windows en Linux. GPL-3.0. | 99 | Draft; native review needed. |
| `es` (neutral; `es-419`/`es-ES`) | Secuenciador tracker microtonal gratis y de código abierto. Afinación en cualquier EDO. macOS, Windows y Linux. GPL-3.0. | 120 | Keep the bio neutral; use `ordenador` (`es-ES`) or `computadora` (`es-419`) in captions if needed. |
| `pt-BR` | Sequenciador tracker microtonal gratuito e de código aberto. Afinação em qualquer EDO. macOS, Windows e Linux. GPL-3.0. | 119 | Brazil. |
| `pt-PT` | Sequenciador tracker microtonal gratuito e de código aberto. Afinação em qualquer EDO. macOS, Windows e Linux. GPL-3.0. | 119 | Portugal; keep separate from Brazil and African Portuguese. |
| `ja` | 無料・オープンソースの微分音トラッカー。任意のEDOに対応。macOS / Windows / Linux。GPL-3.0。 | 62 | Keep `Daruma — 微分音トラッカー` as the display name. |
| `zh-Hans` | 免费开源的微分音 Tracker 音序器。支持任意 EDO 调律。macOS、Windows 与 Linux。GPL-3.0。 | 63 | Simplified Chinese. |
| `de` | Kostenloser Open-Source-Tracker für Mikrotonalität. Beliebiges EDO. macOS, Windows und Linux. GPL-3.0. | 102 | Plain German. |

"French (West/Central Africa)" is a planning label, not a locale code. Pick a
country tag when a caption is written.

## Caption adaptation rules

- For 0.2.0, say the interface, Help sheet, Guide tutorial steps and desktop
  menu come in six languages: English, Russian, Simplified Chinese, Spanish,
  French and Arabic. All translations except English are drafts; the Workflow
  manual prose and `docs/MANUAL.md` stay English. Do not imply the translations
  are reviewed.
- Keep product facts exact in every language: free, GPL-3.0-or-later, macOS 12+
  (Apple silicon and Intel), Windows x86_64, Linux x86_64/arm64, unsigned
  macOS/Windows builds.
- Use local examples in the clip, not in the factual first line: an amapiano
  groove for South Africa, an Afrobeats or highlife groove for West Africa, a
  gnawa phrase for Morocco.
- Check terminology with a local musician, not only a translator: "tracker",
  "EDO", "maqam" and "Scala" are often kept as loanwords.
- Link to GitHub Releases in every language. The link and the checksums are
  language-neutral.

## App localization — first pass done, review pending

The 0.2.0 app has a source-keyed translation layer (`src/i18n.ts`):

1. `src/locales/en.json` is the English catalog (1,930 strings), extracted by
   `python3 scripts/i18n-catalog.py --write` from `index.html` and `src/*.ts`.
2. Preferences → Language selects English, Russian, Simplified Chinese
   (`zh-Hans`), Spanish, French or Arabic. The choice is stored as
   `daruma.locale`; the system language is the fallback. Arabic sets
   `dir="rtl"`.
3. `src/locales/{ru,zh,es,fr,ar}.json` hold parallel translations, checked by
   `python3 scripts/check-i18n.py` (`bun run check:i18n`, part of the build).
4. These are first-pass translations and need a native or local reviewer on the
   main workflow (tracker grid, tuning panel, export) before any release claim.
   The native Tauri menu follows the chosen language (the page sends its menu
   labels to the `set_menu_locale` command, which rebuilds the menu bar with
   the same item ids). The Help sheet is translated as whole HTML blocks:
   `python3 scripts/i18n-help.py --write` rebuilds `help-en.json` (58 blocks)
   and `help-{ru,zh,es,fr,ar}.json` hold the translations, checked by
   `scripts/check-i18n.py`. The Guide tutorial steps are in the main catalog.
   The Workflow manual prose, `docs/MANUAL.md`, canvas-drawn labels and data
   names stay English for now. Note-name notation tables stay as they are;
   they are musical notation, not UI copy.
5. Keep the manual and store pages in step with the app's language list.
   Further locales (`pt-BR`, `ja`, `de`, `pt-PT`, `sw`, ...) need the same
   catalog pass plus a reviewer.
