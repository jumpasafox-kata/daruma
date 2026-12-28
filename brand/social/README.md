# Daruma social launch kit

Plan for launching an international set of social accounts for Daruma. The latest
release is 0.3.1 (Daruma Native keyboard map and block transforms). The 0.2.0
language-update copy is in [language-update.md](language-update.md). Ready-to-post launch copy and the
four-week calendar are in [calendar-and-posts.md](calendar-and-posts.md).

## The short version

- **One handle everywhere:** `@darumasequencer`.
- **One display name:** `Daruma — Microtonal Tracker`.
- **One link in bio:** <https://daruma-releases.vercel.app/>. The project page links GitHub Releases for all builds, the keyboard map guide, source and `SHA256SUMS`, the earlier 0.1.0 Yandex Disk mirror, and the 0.3.1 Gumroad listing. Posts that show a download link use GitHub Releases directly.
- **All builds:** GitHub Releases at <https://github.com/jumpasafox-kata/daruma/releases> carries the macOS, Windows and Linux builds, source, and checksums.
- **Launch with 7 places:** YouTube, X, Instagram, TikTok, Bluesky, Mastodon, and a Discord server.
- **Whole array after launch:** Wave 2 adds Threads, a Facebook page, a WhatsApp Channel, Telegram, SoundCloud, Bandcamp, a founder Reddit account, LinkedIn, and GitHub. Wave 3 adds regional and audio platforms for China, CIS, Japan, Korea, India, and Africa. See [Account array](#account-array).
- **Do not run a separate account per country.** Use one account per platform, then add translated captions, subtitles, and bios. Add separate regional platforms only after the core accounts run well for two to four weeks.
- **Languages and locales:** [languages-and-locales.md](languages-and-locales.md) has the audit, UI language status, locale rules, priorities, and bios. French is split into `fr-FR`, West/Central Africa (`fr-SN` example), and Maghreb (`fr-MA` example); never use one "African French" label.
- **Mirrors:** GitHub Releases is the only complete live mirror. For an Africa-friendly mirror, see [../dist/MIRRORS.md](../dist/MIRRORS.md). No mirror is live in Africa yet.
- **Reserve the name or handle on Threads, Telegram, WhatsApp Channel, SoundCloud, Bandcamp, Facebook, LinkedIn, and Reddit too** so nobody takes them, even if you post there later.

## Product facts to use in posts

- Daruma is a **free, open-source microtonal tracker sequencer** with **any-EDO tuning**.
- Version: **0.3.1** (Daruma Native keyboard map and block transforms). License: **GPL-3.0-or-later**.
- Interface languages: **English, Russian, Simplified Chinese, Spanish, French and Arabic** (right to left). Preferences → Language picks one; the Help sheet, Guide tutorial steps and desktop menu follow it. Translations are a draft and need native review. The 0.2.0 promotion kit is in [language-update.md](language-update.md).
- Downloads: **all builds are on GitHub Releases** at <https://github.com/jumpasafox-kata/daruma/releases> — unsigned **macOS 12+** (Apple silicon and Intel) DMG, unsigned **Windows x86_64** installer, **Linux** `.deb` packages and Flatpak bundles for x86_64 and arm64, the source archive, the keyboard map visual guide `Daruma-Keyboard-Map-0.3.1.pdf`, and `SHA256SUMS`. Gumroad carries the 0.3.1 macOS DMG and 0.3.1 source archive. The Gitee mirror is an optional China copy of the 0.1.0 files with no Windows file; it is not public yet because the Gitee account needs a bound phone number. Mirror status and Africa options: [../dist/MIRRORS.md](../dist/MIRRORS.md).
- **Verify the release before you post.** Open the GitHub Release in a private window, confirm every asset downloads without login, and check `SHA256SUMS`. Do not promise a one-click Linux installer or list on Flathub.
- Features: any-EDO tuning, maqam, Scala `.scl` files, keyboard maps, pattern tracker, Piano Scroll, Chordomat, spiral keyboard, built-in synth/samples/FX, CLAP plugin hosting (Audio Unit and VST3 on macOS), `.drmi` projects, Standard MIDI, WAV bounce, and stems.
- Learning content: four tutorials, including **Techno 01**, and a **31-EDO demo song**.
- The macOS build is **unsigned and not notarized**, and the Windows installer is **unsigned**. Users must follow the install notes. Never hide this or call either build signed.
- Official pages:
  - GitHub Releases (all builds, guide, source and checksums): <https://github.com/jumpasafox-kata/daruma/releases>. The 0.1.0, 0.2.0, 0.3.0 and 0.3.1 releases are live; the 0.3.1 assets were checked on 2026-12-28.
  - Project release page: <https://daruma-releases.vercel.app/>. It links GitHub Releases for all builds, the keyboard map guide, source and `SHA256SUMS`, the earlier 0.1.0 Yandex Disk mirror (different builds with its own `SHA256SUMS`), and the 0.3.1 Gumroad listing.
  - Gumroad (0.3.1 macOS DMG, install notes, and 0.3.1 source archive): <https://strangeloops.gumroad.com/l/daruma>
  - Gitee mirror (optional China copy, no Windows file): **not public yet** because the Gitee account needs a bound phone number. Do not link it in posts until the repository is public and the files are checked without login.
- Credits: Rose directs the project; Buffy (an AI coding agent) wrote most of the implementation. The release page says this openly. Keep that honesty in posts.

## Brand guardrails

| Item | Use | Avoid |
| --- | --- | --- |
| Name | `Daruma` in display copy; `Daruma Sequencer` when the name needs context | `Daruma Audio` |
| Handle | `darumasequencer` | `daruma`, `darumaaudio`, `getdaruma` |
| Mascot | The one-eyed idle doll from `brand/png/daruma-icon-idle-1024.png` | The two-eyed achieved art as a brand logo; any plate or rounded tile behind the doll |
| Colors | Ink `#171512`, warm `#F3EFE6`, muted `#A69D8E`, red `#D0342C` | New brand colors |
| Voice | Plain, curious, musician-to-musician. Show the sound. | Hype words, fake scarcity, "revolutionary", "game-changing" |
| Claims | "Free and open source", "GPL-3.0-or-later", "macOS 12+, Windows x86_64 and Linux builds on GitHub Releases" | "Signed", "notarized", "one-click Linux installer", "on Flathub", "on the Mac App Store", or "available now" when it is not true |

The 0.1.0, 0.2.0, 0.3.0 and 0.3.1 GitHub Releases are live. The 0.2.0 language-update kit in [language-update.md](language-update.md) is ready, with short posts, Discord, Telegram and RedNote copy. Rose asked to hold the rollout until the `v0.2.0` release existed; the release now exists, but no accounts have been created and no posts have been sent. 0.2.0 also keeps the macOS and Windows unsigned-build warning.

`daruma.audio` is the website of an audio design studio, and `@darumaaudio` is that studio's handle on several platforms. `Daruma` is also used by bands and games. Always pair the name with the tracker tagline so people can tell which Daruma this is.

## Account array

### Wave 1: launch day

Create these accounts in this order, and reserve the same name or handle on **Threads, Telegram, WhatsApp Channel, SoundCloud, Bandcamp, Facebook, LinkedIn, and Reddit** at the same time so the name is safe:
**X → Instagram → TikTok → YouTube → Bluesky → Mastodon → Discord.**

| Platform | Handle | Job | Format and cadence | Notes |
| --- | --- | --- | --- | --- |
| X | `@darumasequencer` | Fast updates, clips, replies, music-tech conversation | 5–7 posts a week; pin launch thread | Use short clips and plain text. Reply to microtonal and tracker discussions without spamming. |
| Instagram | `@darumasequencer` | Visual demos, saved posts, Reels | 3 Reels + 1 carousel a week; Stories 2–3 times a week | Creator/business account. Put one link in bio. Use the launch card as post 1. |
| TikTok | `@darumasequencer` | Reach new producers through short tuning demos | 4–5 vertical clips a week; 15–30 s | Same clips can go to Reels and Shorts. Use original demo audio. Keep a 3-second hook. |
| YouTube | `@darumasequencer` | Home for demos, tutorials, search traffic | 1 long video every 1–2 weeks; 2 Shorts a week | Channel description with keywords. Playlists: Start here, 31-EDO demos, Techno 01 tutorials. |
| Bluesky | `@darumasequencer.bsky.social` | Open-source and music-tech audience | 4–5 posts a week | Mirror X text, but write native replies. |
| Mastodon | `@darumasequencer@mastodon.social` | FOSS and Linux music audience | 3–4 posts a week | Add alt text to every image. Use 2–3 hashtags per post. |
| Discord | Server name: `Daruma` | Help, feedback, track sharing, release notes | Announcements and daily replies | Channels: welcome, announcements, general, tracks, help, plugins, dev-log, feedback. Link from the release page after it is ready. |

### Wave 2: add after two to four weeks of steady posting

Pick only the channels that fit the audience you see in Wave 1.

| Platform | Name/handle | Job | Notes |
| --- | --- | --- | --- |
| Threads | `@darumasequencer` | Text posts and Reels | Cross-post from Instagram. |
| Facebook page | `Daruma Sequencer` | Reels, photos, and music groups | Use a Page, not a personal profile. Strong in Africa: 82% of people in a 2025 Africa survey used Facebook. Ask group moderators before posting links. |
| WhatsApp Channel | `Daruma` channel (join link) | Release notes, new clips, one-way updates | Strongest reach in Africa (90% usage in the same survey). Never add people to groups without consent. No unsolicited DMs. |
| Telegram | `@darumasequencer` channel | Release notes and clips | Good for drop notifications, CIS, and Africa. |
| SoundCloud | `@darumasequencer` | Demo tracks and tuning examples | Upload original Daruma demos only. |
| Bandcamp | `Daruma` artist page | 31-EDO demo and tuning examples | Optional. Free original demo tracks only. |
| Reddit | Founder account (`u/...`), not a brand account | Honest feedback and launch discussion | Read each subreddit's rules first. Start with r/microtonal. No link drops without context. |
| LinkedIn | `Daruma` page or founder profile | Music-tech, open-source, and partner updates | Optional. Share build logs and tutorials, not memes. |
| GitHub | `jumpasafox-kata/daruma` | Source, issues, releases | Owned hub, not a daily social feed. |

### Wave 3: regional and audio platforms (after four weeks, with local help)

Start these only after the core accounts run well and a local reviewer can check the language. Keep the global account; do not clone it for every country.

| Platform | Region or language | Job | Notes |
| --- | --- | --- | --- |
| Kwai | Africa and Latin America | Short-video reposts | Optional. Test only if the core clips get traction; verify account access and music rights. |
| Mdundo | Kenya, Nigeria, Tanzania, South Africa, Ghana | Audio demo distribution | Upload original Daruma demos only. This is an audio platform, not a software mirror. |
| Boomplay | Pan-Africa | Audio demo distribution | Original demos only; check creator and distribution terms. |
| Audiomack | Africa-focused streaming | Audio demo distribution | Original demos only; creator upload. |
| Bilibili | China (`zh-Hans`) | Video tutorials and demos | Local reviewer needed. Share GitHub Releases; do not link Gitee until it is public. |
| Weibo | China (`zh-Hans`) | News and clips | Optional; local reviewer needed. |
| Xiaohongshu (RedNote) | China (`zh-Hans`) | Visual guides and short clips | The 9:16 tutorial renders fit this format. |
| Douyin | China (`zh-Hans`) | Short video | Separate from TikTok; local partner needed. |
| VK | CIS (`ru`) | Video and text posts | Yandex Disk mirror carries earlier 0.1.0 builds; Telegram also works there. |
| Note (note.com) | Japan (`ja`) | Devlog and tutorials | Pair with Japanese X and YouTube. Keep the display name `Daruma — 微分音トラッカー`. |
| Naver Blog and KakaoTalk Channel | Korea (`ko`) | Searchable tutorials and updates | Optional; add after Korean captions exist. |
| ShareChat and Moj | India (`hi` and regional languages) | Short video | Optional; test Hindi captions first. |

### Regional and language layer

Keep one global account per platform. Add language to the content, not new accounts for every country. Full rules, locale tags, priorities, bios, and UI language status are in [languages-and-locales.md](languages-and-locales.md).

| Language or locale | What to do | Notes |
| --- | --- | --- |
| English (`en`) | Primary language for all accounts | Keep captions short and easy to translate. |
| French — France (`fr-FR`) | French bios and captions; test with 3 clips | Plain French; avoid Paris-specific idioms. |
| French — West/Central Africa (`fr-SN`, `fr-CI`, `fr-CM`, `fr-CD`) | Write a country-specific caption and ask a local reviewer | "African French" is not one locale. Use local music examples (Afrobeats, highlife). Test "gratuit et libre" against "libre et open source" with the audience. |
| French — Maghreb (`fr-MA`, `fr-DZ`, `fr-TN`) | Separate captions with a local reviewer | Arabic/Darija and Amazigh contact vary by country. Maqam examples fit; Algerian and Moroccan chaâbi are different traditions. |
| Arabic (`ar`, then `ar-EG`/`ar-MA` with review) | Modern Standard Arabic bio and captions; dialects later | RTL text. Never publish dialect copy without a native reviewer. |
| Spanish (`es-419`, `es-ES`) | Neutral bio; localized captions by audience | Not one voice for all markets; use local examples. |
| Portuguese (`pt-BR`, `pt-PT`, `pt-AO`, `pt-MZ`) | Keep Brazil separate; add Portugal; African Portuguese only with a local reviewer | Same rule as French; do not mix variants. |
| Kiswahili (`sw-KE`, `sw-TZ`), Hausa (`ha-NG`), Yoruba (`yo-NG`), Amharic (`am-ET`), isiZulu (`zu-ZA`), Afrikaans (`af-ZA`) | Draft bios and captions with local writers after the core languages | African language coverage is a priority; do not machine-translate without review. |
| Chinese (`zh-Hans`) | Open Bilibili, Weibo, or Xiaohongshu later | Point to GitHub Releases for all builds. Share the Gitee mirror only after it is public. Use localized captions. |
| Japanese (`ja`), Korean (`ko`) | Bios and captions on X, YouTube, and regional platforms | Always write `Daruma — 微分音トラッカー` in Japanese; "Daruma" alone is crowded in Japan. |
| German (`de`), CIS (`ru`, `uk`) | Subtitles and captions on YouTube and Mastodon; VK/Telegram later | Avoid idioms. For CIS, point to Yandex Disk only for earlier 0.1.0 builds and avoid confusion with the Daruma Audio studio. |

## African social platforms and groups

No Daruma social accounts exist yet. These are target communities for after the accounts are created. Join first, read the group rules, and ask an admin before posting a download link. Post once per group. Lead with a short 31-EDO clip or screenshot, not a bare link. Reply to comments. Do not send unsolicited DMs. Say clearly that the macOS and Windows builds are unsigned. For groups in francophone countries, write in the local French of that country (`fr-SN`, `fr-CI`, `fr-CM`, `fr-CD`, `fr-MA`, `fr-DZ`, `fr-TN`); do not reuse one generic "African French" post. WhatsApp is the most-used platform in the 2025 survey; use a Channel for broadcast, and do not join groups to drop links without an admin's permission. See [languages-and-locales.md](languages-and-locales.md).

| Community | Platform / region | Access | Notes |
| --- | --- | --- | --- |
| [r/afrobeatmakers](https://www.reddit.com/r/afrobeatmakers/about) | Reddit / Afrobeats producers | Public to read; Reddit account to post | Free resources are allowed if directly accessible. Describe the tool and message the moderators if unsure. |
| [Best music producers in KENYA](https://www.facebook.com/groups/453136253417575) | Facebook / Kenya (~31.7K members) | Facebook login; join request | Ask admins about software links before posting. |
| [Nairobi Ableton User Group (NAUG)](https://nairobi-ableton.com/) | Community site / Nairobi, Kenya | Public site; meetups | Offer a demo of the tuning workflow. |
| [Nigeria Artistes & Music Producers Network](https://www.facebook.com/groups/1865511777009085) | Facebook / Nigeria (~15.1K members) | Facebook login; public group | Ask admins about software links before posting. |
| [SA Amapiano Producers](https://www.facebook.com/groups/361604882101334) | Facebook / South Africa (~59K members) | Facebook login; join request | Ask admins about software links before posting. |
| [Afro House DJs, artists, producers and composers](https://www.facebook.com/groups/1969407879838401) | Facebook / Afro house and afro-tech | Facebook login; join request | The description welcomes tools. Ask admins before posting a standalone app link. |
| [TSA Hub](https://tsahub.online/) | Web community / pan-African | Free account; login | Use [Independent Artist Resources](https://tsahub.online/group/22/) or [Find a Collaborator](https://tsahub.online/group/23/). Share a demo, not a bare link. |
| [Music In Africa](https://musicinafrica.net/) | Portal and social pages / pan-African | Public pages | Share useful tuning and music content. Follow the [community guidelines](https://musicinafrica.net/legal/community-guidelines/). No hosted group was verified. |
| [Santuri East Africa](https://santuri.org/) | Hub / Nairobi | Public site; workshops | Approach as a partner or offer a demo, not an open posting board. |

Skip the South African Music Producers Forum for link posts: its indexed rules allow only SoundCloud download links.

Suggested post (use only after joining and reading the rules):

`Daruma is a free, open-source microtonal tracker with any-EDO tuning. Rose made it with Buffy, an AI coding agent. It runs on macOS, Windows and Linux. Here is a 20-second 31-EDO demo. Builds, source and checksums: https://github.com/jumpasafox-kata/daruma/releases. GPL-3.0-or-later. The macOS and Windows builds are unsigned; read the install notes first. Feedback welcome.`

## Handle check

Checked on 2026-12-22:

| Handle | YouTube | GitHub | Mastodon (`mastodon.social`) | Bluesky (`darumasequencer.bsky.social`) | Telegram | SoundCloud |
| --- | --- | --- | --- | --- | --- | --- |
| `darumasequencer` | No channel found | No account found | No account found | Profile not found | No public channel preview found | Not verified (check at sign-up) |

X, Instagram, TikTok, and Threads could not be verified without signing in. The TikTok test was inconclusive: it showed the same "couldn't find" page for known handles. SoundCloud returned 404 for known handles too, so treat it as unverified. Web search found no `darumasequencer` profile. **Confirm every handle at sign-up and reserve them before announcing anything.**

Do not use:
- `@darumaaudio` or `daruma.audio` — Daruma Audio, an audio design studio.
- `@daruma` — many unrelated accounts use this.
- `@daruma_games`, `@DarumaMusic`, `@darumatheband` — other brands and bands.

## Profile copy

### Display name

`Daruma — Microtonal Tracker`

### English bios

| Platform | Bio | Characters |
| --- | --- | --- |
| X (limit 160) | Free, open-source microtonal tracker sequencer. Any-EDO tuning. Pattern tracker, Chordomat, spiral keyboard. macOS, Windows + Linux. GPL-3.0. | 143 |
| Instagram (limit 150) | Free, open-source microtonal tracker. Any-EDO tuning, Chordomat, spiral keyboard. macOS, Windows + Linux. GPL-3.0. | 116 |
| TikTok (limit 80) | Any-EDO microtonal tracker. Free + open source. macOS, Windows & Linux. | 71 |
| Bluesky (limit 256) | Free, open-source microtonal tracker sequencer for macOS, Windows and Linux. Any-EDO tuning, pattern tracker, Chordomat, spiral keyboard. GPL-3.0-or-later. Made by Rose and Buffy (AI). | 186 |
| Mastodon (limit 500) | Daruma is a free, open-source microtonal tracker sequencer with any-EDO tuning: maqam, Scala .scl files, and keyboard maps. Pattern tracker, Piano Scroll, Chordomat, and spiral keyboard all read the same scale degrees. Host CLAP plugins (AU/VST3 on macOS). Export MIDI, WAV, and stems. macOS 12+, Windows x86_64 and Linux. GPL-3.0-or-later. #microtonal #xenharmonic #FOSS #tracker #LinuxAudio | 392 |
| Threads (limit 500) | Free, open-source microtonal tracker sequencer. Any-EDO tuning, pattern tracker, Chordomat, spiral keyboard. macOS, Windows + Linux. GPL-3.0-or-later. | 152 |

### YouTube channel description

```text
Daruma is a free, open-source microtonal tracker sequencer with any-EDO tuning. Write in 31-EDO, a maqam, a Scala scale, or a keyboard map. The pattern grid, Piano Scroll, Chordomat, and spiral keyboard all read the same scale degrees.

The interface comes in six languages: English, Russian, Simplified Chinese, Spanish, French and Arabic (right to left). The translations are a first draft and need native review.

Built-in drums, bass, plucks, pads, bells, and samples. Host CLAP plugins; Audio Unit and VST3 on macOS. Export .drmi, MIDI, WAV, and stems.

Free 0.3.1 for macOS 12+ (Apple silicon and Intel), Windows x86_64, and Linux x86_64 or arm64. GPL-3.0-or-later. Made by Rose and Buffy (AI).

All builds, source and checksums: https://github.com/jumpasafox-kata/daruma/releases
Project page: https://daruma-releases.vercel.app/
Gumroad (macOS DMG and source archive): https://strangeloops.gumroad.com/l/daruma
```

### Short bio in other languages

The full bio table for every locale (Spanish, Brazilian and European Portuguese, Japanese, Simplified Chinese, German, French — France / West/Central Africa / Maghreb, Arabic, Kiswahili, Afrikaans) is in [languages-and-locales.md](languages-and-locales.md#bios). All bios fit Instagram (150) and X (160); Arabic, Kiswahili, Afrikaans and the two African French variants need native or local review before posting.

Suggested localized display names:
- Spanish / Portuguese / French (all variants): `Daruma — Tracker Microtonal`
- Japanese: `Daruma — 微分音トラッカー`
- Chinese: `Daruma — 微分音 Tracker`
- German: `Daruma — Mikrotonaler Tracker`
- Arabic (draft): `Daruma — تراكر ميكروتوني`

## Ready-to-upload assets

Run `python3 brand/tools/social_art.py` to rebuild them. They use only the one-eyed app icon and the existing cover palette.

| File | Size | Use |
| --- | --- | --- |
| `brand/dist/social/avatar-1024.png` | 1024×1024 | Profile picture on every platform |
| `brand/dist/social/avatar-512.png` | 512×512 | Smaller upload limits |
| `brand/dist/social/banner-1500x500.png` | 1500×500 | X, Bluesky, and Mastodon header |
| `brand/dist/social/banner-youtube-2048x1152.png` | 2048×1152 | YouTube channel art; key text sits in the safe area |
| `brand/dist/social/launch-card-1080x1350.png` | 1080×1350 | First Instagram/Threads post, pin image, and link card |
| `brand/dist/gumroad/thumbnail-1024.png` | 1024×1024 | Square launch post (already exists) |
| `brand/dist/gumroad/cover-1280x720.png` | 1280×720 | 16:9 video thumbnail or end card (already exists) |

The avatars and banners are distribution art, not new mascot art. Edit `brand/tools/social_art.py`, not the PNG files.

## Setup checklist

1. **Pick the email and password manager.** Use an email you control for every account. Use a unique password for each account. Turn on two-step verification everywhere. Keep recovery codes offline. Do not send codes or passwords to anyone in chat.
2. **Reserve handles.** Create X, Instagram, TikTok, YouTube, Bluesky, and Mastodon accounts with `darumasequencer`. Also reserve the same name or handle on Threads, Telegram, WhatsApp Channel, SoundCloud, Bandcamp, Facebook, LinkedIn, and Reddit, even if you post there later. Keep the names in your password manager. If a handle is taken, stop and pick a new name before you post.
3. **Upload the brand kit.** Avatar on every account. `banner-1500x500.png` on X, Bluesky, and Mastodon. `banner-youtube-2048x1152.png` on YouTube. Add the launch card to Instagram.
4. **Set names and bios.** Use the display name from above and the bio for the account's locale from [languages-and-locales.md](languages-and-locales.md#bios). Have a local speaker review the African French, Arabic, Kiswahili, and Afrikaans drafts first. The release page is live: use the official release page as the single bio link on every platform and check that it links to GitHub Releases for all builds.
5. **Set categories and contact details.** YouTube: Music or Science & Technology. Instagram: Software or Musical Instrument. TikTok: Music. Add a contact email you check. Leave your home address and personal phone number out of public fields.
6. **Prepare YouTube.** Upload the banner, write the description above, create the playlists, and set a channel trailer. Pin a comment on each video with the download link.
7. **Create the Discord server.** Use the avatar as the server icon. Add the channels listed in Wave 1. Write short rules: be kind, no spam, no piracy, credit other people's work, no unsolicited DMs. Make an invite link and add it to the release page after the server is ready.
8. **Pin the launch post.** Pin the X thread, the Instagram launch card, and the YouTube trailer.
9. **Check the release page and GitHub Release.** Add the social links to <https://daruma-releases.vercel.app/> when the accounts exist. Check on a phone that the project page links to GitHub Releases, that the GitHub Releases page opens without login, that every asset downloads, and that the Gumroad downloads work.
10. **Post the launch, then reply.** For the first 48 hours, reply to every real comment and question. Do not mass-follow or mass-message.

## Launch-day order

The timed launch sequence is the Week 1 table in [calendar-and-posts.md](calendar-and-posts.md#week-1-launch). It is the single schedule; do not keep a second copy here.

- Record the 20-second 31-EDO clip and the 60-second trailer before launch day. Check all bios and links on a phone.
- Reddit is in the Day 2 row. Post only if the subreddit rules allow it, and do not cross-post the same link to many subreddits on the same day.

## Weekly rhythm

- **Monday:** 20 minutes to pick the week's four short clips and one long video. Check last week's numbers.
- **Tuesday:** Record the week's screen clips in one sitting. Use the 31-EDO demo and the tutorials. No camera or microphone is required; use on-screen text and the demo audio.
- **Wednesday:** Publish one clip on TikTok, Reels, and Shorts. Post a text thread on X, Bluesky, and Mastodon.
- **Thursday:** Publish a second clip and one carousel or explainer.
- **Friday:** Publish a third clip and reply to the week's comments. Review the scorecard.
- **Saturday or Sunday:** One longer video or tutorial, plus the next week's plan.

Batch the work. Ten 20-second clips recorded in one session can feed TikTok, Reels, and Shorts for two weeks. Schedule natively where you can: YouTube Studio, TikTok's scheduler, and Meta Business Suite. Avoid paying for a social media manager until the accounts show steady growth.

## What to measure

Choose **downloads** as the main goal for 0.1.0. Track these each Friday:

| Metric | Where to look | Why it matters |
| --- | --- | --- |
| Downloads / release views | GitHub release asset counts, Gumroad dashboard, and release page analytics | Shows whether attention turns into downloads |
| Link clicks | Platform analytics or tagged links | Shows which platform sends people to the release page |
| 3-second retention | TikTok, Reels, Shorts | Shows whether the first frame stops the scroll |
| Watch time / average view | YouTube | Shows whether demos and tutorials hold attention |
| Saves and shares | Instagram, X, Bluesky, Mastodon | Shows whether people find it useful |
| Followers | Each platform | Useful, but not the main goal |
| Discord active members and replies | Discord | Shows whether a real community is forming |

Set numerical targets after the first week's baseline. Do not judge a platform on one post. Review after four weeks: keep the two channels with the best saves, replies, or downloads; drop or reduce the rest.

## Rules for a safe launch

- Signs-ups, email checks, and phone checks must happen in your browser. Never paste passwords or codes into this chat.
- Do not use a VPN to make accounts look like they are in another country. Use your real location and add languages to the content instead.
- Read subreddit and Facebook group rules before posting. Many ban self-promotion without prior participation. Ask moderators when in doubt.
- Only use Daruma demo songs, tutorials, and original recordings in videos. Do not use commercial music, other people's plugin presets, or the `inspiration/` art.
- Label AI-generated content if a platform asks. The project already credits Buffy as an AI coding agent; keep that visible on the release page and About sections.
- Never describe the macOS build as signed or notarized, or the Windows installer as signed. When you share either build, also share the install steps or link the GitHub Release notes.
- Keep Yandex Disk labeled as earlier 0.1.0 builds with its own checksums, and Gumroad as the 0.3.1 macOS DMG and 0.3.1 source archive with its own checksums on the listing page. Do not link Gitee until it is public and every file downloads without login. No Africa mirror is live yet; before linking any new mirror, read [../dist/MIRRORS.md](../dist/MIRRORS.md) and verify every file against `SHA256SUMS`.
- Do not use one generic "African French" or "African Portuguese" caption. Use a country locale (`fr-SN`, `fr-CI`, `fr-MA`, `pt-AO`, and so on) and a local reviewer.
- "Daruma" is a crowded name. Do a trademark search before you sell merchandise or paid products. This is not legal advice.

## Next steps that need you

1. Create the accounts and finish the email/phone/2FA steps in your browser. Share nothing secret with me.
2. Reserve the `darumasequencer` handle on all core, Wave 2 and Wave 3 platforms where it is available.
3. Upload the assets and paste the bios.
4. Tell me which handles were available and which platforms are live. I can then draft the first two weeks of platform-specific posts, make more carousel slides or video thumbnails, and update the release page with the new social links and the GitHub Releases link.
5. Pick the Africa mirror in [../dist/MIRRORS.md](../dist/MIRRORS.md) (Bunny.net Johannesburg or Cloudflare R2) and sign in in your browser. I can then upload the eight files and verify their checksums.
