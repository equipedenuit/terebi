# Building Terebi for Android

Terebi for Android ([bee-san/telly#24](https://github.com/bee-san/telly/issues/24)) is the same app built for Android: the PC gets shows ready, and the phone plays copies of them offline, looks words up and adds cards to AnkiDroid ([the manual](manual.md#-telly-on-your-phone) says what it does). Its Android project is `src-tauri/gen/android`.

## What you need

- The Android SDK with an NDK, and `ANDROID_HOME`, `ANDROID_SDK_ROOT` (the same folder, or Gradle refuses) and `NDK_HOME` pointing at them.
- Rust with the Android targets: `rustup target add aarch64-linux-android x86_64-linux-android`.
- JDK 17.
- CMake and git, for Hoshidicts (the dictionary engine, C++), which the build compiles into the app.

## Building

```sh
npm ci
npm run prepare:hachidori    # the pinned Hachidori
npm run prepare:hoshidicts   # the source of its dictionary engine, into src-tauri/vendor/hoshidicts
npx tauri android build --target aarch64 --apk           # for a phone
npx tauri android build --debug --target x86_64 --apk    # for an x86_64 emulator
```

`npm run android` does the first three steps and the build.

A release APK is signed with the key in `src-tauri/gen/android/keystore.properties` (kept out of git):

```properties
storeFile=/path/to/telly.jks
storePassword=…
keyAlias=…
keyPassword=…
```

Without that file it comes out unsigned (`app-universal-release-unsigned.apk`), and you sign it with `apksigner` from the SDK's build-tools before installing it.

## The PC's address

`TELLY_PC=<Tailscale address>:8775` in the build's environment is the first address the app tries. Without it, the PC is looked for on the local network, or its address is typed once.

This fork's application ID is `com.telly.player.fork`, so it is installed beside the official app. It does not look for updates.

## Clips on cards: FFmpegKit

Cards' pictures and audio are cut on the phone with [FFmpegKitNext](https://github.com/arthenica/ffmpeg-kit-next), an FFmpeg for Android. Its `.aar` is in `src-tauri/gen/android/app/libs/`, so every build has it, the release's included, and there's nothing to build first. `release.yml` stops when the `.aar` isn't there, and again when the finished APK hasn't FFmpegKit's libraries for a phone.

FFmpegKitNext publishes no packages, so `.github/workflows/ffmpegkit.yml` builds the `.aar` from the commits pinned in it, for arm64-v8a (phones) and x86_64 (the emulator), with SVT-AV1 and Opus, which write the clips, and dav1d, which reads AV1 episodes. `BUILD.txt` beside the `.aar` says what it was built from and its sha256. To update it, change the commits in the workflow and push that: the run leaves both files under Artifacts, to commit in place of these.

`TellyPlugin.kt` finds FFmpegKit's classes by name, so `proguard-rules.pro` has a release build keep them. Nothing in the `.aar` is GPL-only (FFmpeg is LGPL 3 as it's built there), and the licences of all of it are in the APK as `assets/ffmpegkit-licences.txt`: change that with the `.aar`.

## What's different on the phone

- The backend starts only what the phone does: copying episodes from the PC (`phone.rs`) and line search. Nothing is converted, synced, downloaded or premined there: the pages ask the PC (`pc_call` in `phone.rs`).
- `GettingService.kt` keeps Terebi running with the screen off while episodes come from the PC.
- FireRedVAD (subtitle sync), the single-instance plugin and Hachidori's windows are left out of the Android build.
- `TellyPlugin.kt` is what the pages ask of Android: the player's whole screen, FFmpegKit, and the cards AnkiDroid (or kuma3, its fork) is asked to add (`AnkiApp.kt`).
- On a device with a second screen, `SecondScreen.kt` shows Terebi's page `/second` there in a `Presentation` while the activity is started. That page is in a plain WebView whose requests are answered by the main WebView's client, so it has Terebi's pages, fonts and covers but can't call the backend: the pages on the main screen say what it shows and are told what's touched (`src/lib/second.svelte.ts`). Its window doesn't take the focus while the main screen has it, so a touch there leaves the controller with the main screen; while the main screen hasn't (a screen just plugged in takes the focus for its own launcher), it takes the keys and hands them on.
- A controller's buttons reach `MainActivity` as keys and stick movements; `Pad.kt` names them and tells the page (`src/lib/pad.svelte.ts`), which moves the ring and repeats a held direction. Nothing depends on what the WebView does with a controller.
- Lookups are the backend's (`lookups.rs`): Hoshidicts is compiled into the app (`build.rs`), and each of your dictionaries is installed into a folder on the phone and read from there. `TELLY_NATIVE_LOOKUPS=1` builds it into Terebi on a PC too, which is how `lookups.rs`'s tests run: `TELLY_NATIVE_LOOKUPS=1 cargo test --manifest-path src-tauri/Cargo.toml --lib lookups`.

## Trying it against a PC

`npm run devserver -- <data dir>` runs Terebi's backend as the PC does, on port 8785, so that it works beside an open Terebi. Build the app with `TELLY_PC=<Tailscale address of the PC>:8785` and open it in an emulator.
