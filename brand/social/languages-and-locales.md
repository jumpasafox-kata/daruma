# Languages and locales — Daruma 0.1.0

Companion to [README.md](README.md) and [calendar-and-posts.md](calendar-and-posts.md).
Run this audit again before any release that claims a new language.

## What exists now (checked 2026-12-23)

| Surface | Current state |
| --- | --- |
| App interface | **English only.** `index.html` is `<html lang="en">`; `src/` has no i18n, locale or translation files. UI strings live in `index.html` and TypeScript. |
| App note names | **21 notation views**, not UI languages: Names, Glyphs, Hex, I Ching, Maqam, Arabic, Farsi, Russian, Chinese, Japanese, Korean, French, Spanish, Inuktitut, Runic, Ogham, Old Hungarian, Coptic, Gothic, Sargam, Jianpu. They change note labels only. French uses fixed-do (`Do Ré Mi Fa Sol La Si`, sharp = `dièse`) and works for France and francophone Africa; no separate note-name table is needed for African French. |
| Manual (`docs/MANUAL.md`) | English only. |
| Project page (`brand/site/`) | English only. |
| Gumroad and itch copy | English only. |
| Tutorial videos | English on-screen captions only. |
| Social kit bios | English, Spanish, Brazilian Portuguese, Portuguese (Portugal), Japanese, Simplified Chinese, German, French (France, West/Central Africa example, Maghreb example), plus draft Arabic, Kiswahili and Afrikaans bios. No human review of the drafts yet. |
| Social captions and calendar | English launch copy; draft localized launch captions for the French variants, Spanish, Portuguese (Portugal), Arabic, Kiswahili and Afrikaans are in `calendar-and-posts.md`. The Week 2 localization test schedules `fr-FR`, `fr-SN`, `es` and `ja` clip captions; none posted yet. |

**Answer: no.** The app UI is not localized at all. The social kit has partial
language coverage: bios and draft launch captions now exist for the priority
locales below, but no single "all languages" set can ship at once. The tiers
below set a realistic order.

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

- Say "the app interface is in English for 0.1.0" in long descriptions or
  replies when someone asks. Do not imply the UI is translated.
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

## App localization — next step, not done

The 0.1.0 app has no translation layer. Adding one is a separate code change:

1. Move UI strings from `index.html` and `src/` into one English source file.
2. Add a language picker that stores a BCP 47 locale, starting with `en`.
3. Add `fr-FR`, `fr-SN`, `es`, `pt-BR`, `ja`, `zh-Hans` UI files only after a
   reviewer checks the main workflow (tracker grid, tuning panel, export).
4. Keep note-name notation tables as they are; they are musical notation, not
   UI copy.
5. Keep the manual and store pages in step with the app's language list.
