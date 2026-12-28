<p align="center"><img src="src-tauri/icons/icon.png" width="110" alt=""></p>

<h1 align="center">Terebi</h1>

<p align="center"><b>Learn Japanese from anime, on the PC and on the phone.</b></p>

<p align="center">Terebi is a fork of <a href="https://github.com/bee-san/telly">Telly</a> by bee-san, under GPL-3.0-or-later.<br>
The app icon is the <a href="https://www.irasutoya.com/2013/01/blog-post_9868.html">ブラウン管テレビ illustration</a> by いらすとや (Irasutoya), used under <a href="https://www.irasutoya.com/p/terms.html">its terms of use</a>.</p>

<br>

![Looking up ゴチャゴチャ in a subtitle line with Hachidori](docs/lookup.webp)

Terebi finds Japanese subtitles for your rips and syncs them. Hover over a word to look it up, and mine it to Anki with the moving picture and the line's audio. Everything gets ready in the background, so you just press play.

## 📺 Previously on, like on TV

Come back to a show and Terebi opens on a recap: the story so far, then the key moments from last time, cut together like a TV recap. Press **E** on any line and Claude explains it, grammar and all. The recap only uses what you've watched, so nothing ahead is spoiled.

![Previously on: the moments from the episode you left, each with a caption, then the episode starts](docs/previously-on.gif)

## 🎨 Make old rips look new

Anime4K upscaling, denoising and sharpening, stacked in the order you pick and remembered for each show. Or watch it on a Trinitron.

![Filters: clicking Anime4K, Restore and others on and off, each tile showing the frame through its filter](docs/filters.gif)

## 📚 Pick what you're ready for

Your library shows how much of each show's vocabulary you already know, so you can sort or filter by it and start with what you can follow.

![The Library: what you're watching, then every show with the share of its words you know](docs/library.webp)

## 🗂️ Every season in one place

Each anime is listed once, its seasons and movies inside, in the order they came out, with how far you are through each.

![K-ON!'s page: its two seasons and its movie, with how much of each you've watched and the next episode](docs/seasons.webp)

## 📛 Know who's who

Terebi builds a dictionary of the characters in what you're watching, with their portraits, and colours their names in the subtitles.

![ハク looked up in a subtitle line: his name card from Terebi characters, with his portrait](docs/names.webp)

## 📱 Take it with you

Terebi for Android has the same pages as the PC. Search for an anime and download it from the phone: the PC gets it ready, and the episodes come to the phone through Tailscale. Tap a word to look it up, add it to AnkiDroid, and your PC knows where you got to when you're home. A handheld's controller does all of it too. On one with two screens, the second lists the lines and shows what a word means. See [Terebi on your phone](docs/manual.md#-telly-on-your-phone).

## 💡 Find what to watch next

Recommendations from AniList's users, weighed across your whole library and your AniList list.

![Recommended: anime to watch next, each with the shows in your library it's recommended from](docs/recommended.webp)

## 📊 Watch yourself get better

Time watched, cards mined and words known, over a week, a month, a year or all time.

![Stats for 7 days: time watched, episodes, lines, cards mined, each day's watching and words known](docs/stats.webp)

## ✨ And more

- 🎯 **Subtitles that fit:** found on Jimaku and synced to your rip, even files timed to a TV broadcast, ad breaks and all
- 🃏 **Cards that move:** every card you mine gets an animated picture of the line, and its audio
- 💬 **English when you need it:** hold **Tab** for the rip's own English line
- 🔊 **Boost dialogue:** quiet speech comes up and loud music comes down, so you catch every word
- 🎬 **Dramas and films too:** Japanese live action is found on TMDB, with its poster and subtitles
- 📝 **Premining:** learn the next episode's new words before you watch it
- 🗣️ **Every line a word is said in,** across your whole library, ready to play
- 🪟 **A small player** that stays on top of a game, lookups and all
- ⏭️ **Skip opening and outro,** from the rip's chapters or AniSkip
- 🤖 **No subtitles anywhere?** Terebi makes them with Kanaria, right on your PC
- ⬇️ **Downloads built in:** off until you add a search site you have the right to download from; then find releases of a show and download them with Terebi's own torrent client, which picks up where it was when the connection drops. Each episode joins your library as it finishes. Download only what you have the right to.
- 📈 **AniList and Tidepool** log what you watch for you

## 🆚 Why Terebi?

| Without Terebi | With Terebi |
|---|---|
| Find subtitles, download them, line them up with your rip | Found and synced for every episode, in the background |
| Set up a dictionary popup over your video player | Hover over a word, and the episode pauses while you read |
| Take a screenshot and cut the audio for every card | Every card gets the moving picture and the line's audio |
| Try to remember what happened last time | **Previously on** |

## 🚀 Get started

1. **[Download Terebi](https://github.com/bee-san/telly/releases/latest)** and run the installer.
2. Tell it where your rips are. The setup finds ffmpeg, Anki, your dictionaries and Claude Code itself, and asks only for what it can't find.
3. Press play.

📖 Everything else, from every shortcut to how subtitles are matched, is in **[the manual](docs/manual.md)**.

<br>

<p align="center">
  <sub>Built on <a href="https://github.com/bee-san/hachidori">Hachidori</a>, <a href="https://jimaku.cc">Jimaku</a>, <a href="https://github.com/ikatson/rqbit">librqbit</a>, <a href="https://anilist.co">AniList</a>, <a href="https://github.com/bloc97/Anime4K">Anime4K</a>, <a href="https://github.com/Morgawr/michadame">michadame</a>, <a href="https://github.com/FireRedTeam/FireRedVAD">FireRedVAD</a> and <a href="https://claude.com/claude-code">Claude Code</a>. GPL-3.0-or-later.</sub>
</p>
