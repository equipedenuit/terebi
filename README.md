<p align="center"><img src="src-tauri/icons/icon.png" width="110" alt=""></p>

<h1 align="center">Terebi</h1>

<p align="center"><b>Learn Japanese from anime, on your computer and on your phone.</b></p>

Terebi plays the anime you have with Japanese subtitles, found and synced for you. Tap or hover over a word to see its meaning, ask for an explanation of a line, and send new words to Anki with the picture and the audio of the scene.

Terebi runs on a Linux computer. The Android app has the same library: your computer prepares the episodes, and your phone plays them, even without a connection.

Terebi is a fork of [Telly](https://github.com/bee-san/telly) by bee-san, which does most of the work described here. This fork adds a Linux version, a redesigned interface, translations, and an Android app that connects without a code. For Windows, use Telly.

## Features

### Watch

<p align="center"><img src="docs/screenshots/desktop.jpg" alt="The library on a computer" width="100%"></p>

<p align="center">
  <img src="docs/screenshots/library.jpg" alt="The library on a phone" width="300">
</p>

- **Subtitles that fit.** Terebi looks for Japanese subtitles on Jimaku, and syncs them to your video. When there are none, it can generate them on your computer.
- **One library.** Each anime is listed once, with its seasons and movies. Terebi remembers where you stopped, on both devices.
- **Previously on.** When you come back to a show, a short recap covers what you have already watched, without spoilers.
- **Statistics.** See the time watched, the cards added, and the words known.

### Understand

<p align="center">
  <img src="docs/screenshots/reading.jpg" alt="The player on a phone held upright, with the lines written vertically" width="300">
  <img src="docs/screenshots/dict.jpg" alt="The dictionary, opened from a word of the line" width="300">
</p>

<p align="center"><img src="docs/screenshots/player.jpg" alt="The player on a phone, with buttons on both sides of the picture" width="100%"></p>

<p align="center"><img src="docs/screenshots/explain.jpg" alt="The explanation of a line, with its translation and vocabulary" width="100%"></p>

<p align="center"><img src="docs/screenshots/translation.jpg" alt="A French translation under the Japanese subtitles" width="100%"></p>

- **Instant dictionary.** Look up any word in the subtitles, with your own Yomitan dictionaries.
- **Explanations.** **Explain** translates the line, and then explains its words and grammar. You can also ask your own question.
- **Translations on demand.** Translate a single line or a whole episode, into French or English. Show the Japanese alone or both.

### Remember

- **Anki cards in one tap.** Each card holds the word, its definitions, the line, its audio, and a picture of the scene. On the phone, cards go to AnkiDroid.

### On your phone

- **Episodes to go.** Choose an episode, and your computer sends it to your phone. The next ones follow on their own.
- **Sideways or upright.** Hold the phone sideways for the full picture, or upright to read the lines under it. The lines are written vertically, as in a Japanese book, or horizontally.

## Requirements

- A 64-bit **Linux** computer (x86-64)
- Your own **anime files**
- A free [Jimaku](https://jimaku.cc) API key, for subtitles, and a free [AniList](https://anilist.co) account, for the details of each show
- An [OpenRouter](https://openrouter.ai) key, or [Claude Code](https://claude.com/claude-code) installed and signed in, for explanations, recaps, and translations. The phone always uses OpenRouter.
- An **Android** phone (optional)

The commands below are for **Debian, Ubuntu, and their derivatives**. On other distributions, install the same programs with your package manager.

## Installation

There is no ready-made package yet, so you build Terebi yourself. Run each command in a terminal. Commands that start with `sudo` ask for your password.

### 1. Install the required tools

```bash
sudo apt update
sudo apt install -y git curl bzip2 ffmpeg build-essential cmake pkg-config file \
  libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev libssl-dev libxdo-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Install [Node.js](https://nodejs.org/en/download) 24 as well. Close and reopen the terminal, and then check that `cargo --version` and `node --version` both work.

### 2. Download Terebi

```bash
git clone https://github.com/equipedenuit/terebi ~/terebi
cd ~/terebi
npm ci
npm run prepare:hachidori
npm run prepare:hoshidicts
mkdir -p src-tauri/sherpa-onnx
curl -L https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.4/sherpa-onnx-v2.0.4-linux-x64-shared-lib.tar.bz2 \
  | tar xj --strip-components=1 -C src-tauri/sherpa-onnx
```

### 3. Build and install Terebi

```bash
cd ~/terebi
TELLY_NATIVE_LOOKUPS=1 SHERPA_ONNX_LIB_DIR=$PWD/src-tauri/sherpa-onnx/lib npx tauri build --bundles deb
sudo apt install ./src-tauri/target/release/bundle/deb/Terebi_*.deb
```

The first build can take a while.

### 4. Set up Terebi

Open **Terebi** from the application menu. The setup asks for the folders that hold your anime and for your keys, and then looks for FFmpeg, Anki, and your dictionaries. Terebi never moves or changes your files.

Import dictionaries in **Settings**, **Dictionaries and Names**, or in the settings of the phone. They must be in the Yomitan format (`.zip` files). [Jitendex](https://jitendex.org/) is a good start for Japanese to English, and [the Yomitan dictionary list](https://yomitan.wiki/dictionaries/) has others.

### 5. Connect Anki (optional)

1. Install [Anki](https://apps.ankiweb.net/) on your computer.
2. In Anki, open **Tools → Add-ons → Get Add-ons**, enter `2055492159` to install **AnkiConnect**, and restart Anki.
3. In Terebi, open **Settings → Cards and Anki** to choose the deck, the note type, and the fields.

### 6. Use Terebi on your phone (optional)

[Tailscale](https://tailscale.com/) links your devices through a free private network.

1. Install [Tailscale](https://tailscale.com/download) on your computer and on your phone, and sign in with the same account on both.
2. In Terebi on your computer, open **Settings → Playback**, and turn on **Share with Terebi on the phone**.
3. Build the Android app by following [the Android guide](docs/android.md), and install it on your phone.
4. Open Terebi on your phone. If your computer is not found, enter its Tailscale address and press **Connect**.

Use the same version of Terebi on both devices.

## Privacy and risks

Your library, history, and keys stay on your own devices, and the keys are kept unencrypted. Terebi has no analytics.

A service is contacted only when a feature needs it:

| Feature | Service | What it receives |
|---|---|---|
| Subtitles | Jimaku | The shows you have |
| Show details and covers | AniList, TMDB | The shows you have, and what you watch if you sign in to AniList |
| Explanations and recaps | Anthropic through Claude Code, or OpenRouter | The subtitles each question is about |
| Translations | Anthropic through Claude Code, or OpenRouter | The lines to translate and a few lines around them |
| New versions | GitHub | A request with your IP address |

Keep in mind:

- **Sharing is for your own devices.** Do not forward port 8775 or make it public.
- **OpenRouter costs money.** Set a credit limit on your key, and check the [OpenRouter privacy policy](https://openrouter.ai/privacy).
- **AI makes mistakes.** Check an explanation that looks odd in a dictionary.
- **Downloads are your responsibility.** Terebi includes a torrent client, which stays off until you add a search site. It shares your IP address with other people. Download only what you have the right to.

## Troubleshooting

| Problem | Solution |
|---|---|
| The phone cannot find the computer | Check that Tailscale is on and that Terebi is open on the computer, with sharing turned on. |
| The build cannot find `libonnxruntime.so` | Run the last command of step 2 again. |
| Dictionaries do not appear | Check that they are `.zip` files, and choose their folder in **Settings → Dictionaries and Names**. |
| Something else does not work | Open **Settings → Overview**, which lists what is missing. |

## Learn more

- [The manual](docs/manual.md) covers every feature and shortcut. It comes from Telly, so some parts describe the Windows version.
- [The Android guide](docs/android.md) explains how to build the phone app.

## Credits and license

Terebi is licensed under **GPL-3.0-or-later**, like [Telly](https://github.com/bee-san/telly) by bee-san, on which it is based. It is built on [Hachidori](https://github.com/bee-san/hachidori), [Jimaku](https://jimaku.cc), [librqbit](https://github.com/ikatson/rqbit), [AniList](https://anilist.co), [Anime4K](https://github.com/bloc97/Anime4K), [michadame](https://github.com/Morgawr/michadame), [FireRedVAD](https://github.com/FireRedTeam/FireRedVAD), [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx), and [Claude Code](https://claude.com/claude-code).

The design follows [Obi](https://github.com/equipedenuit/obi), shared with Mimizuku, Hitaru, and Fukidashi. The fonts are [Instrument Sans](https://github.com/Instrument/instrument-sans) and [Shippori Mincho](https://github.com/fontdasu/ShipporiMincho), both under the SIL Open Font License.

The app icon is the [ブラウン管テレビ illustration](https://www.irasutoya.com/2013/01/blog-post_9868.html) by いらすとや (Irasutoya), used under [its terms of use](https://www.irasutoya.com/p/terms.html). The anime pictured in the screenshots belong to their respective owners.
