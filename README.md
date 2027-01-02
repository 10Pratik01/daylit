# Daylit apps

A one-screen planner for **macOS**, **iPhone / iPad**, **Android** and **Windows**. The apps work fully offline. Sign in to a Daylit
website to sync, either one shared ("Combined") planner across all your devices or a separate planner per device.

| Platform | Stack | Folder |
|---|---|---|
| macOS 14+ | Swift · SwiftUI · WidgetKit | `mac/` |
| iOS / iPadOS 17+ | Swift · SwiftUI (shares `mac/Shared` and the Mac screens) | `ios/` |
| Android 8+ | Kotlin · Jetpack Compose · Glance widgets | `android/` |
| Windows 10/11 | Rust · egui/eframe (one `.exe`, no runtime) | `windows/` |

Shared contract for all platforms: [`shared/SPEC.md`](shared/SPEC.md) (data model, merge rules, sync API, calendar rules,
projects, assistant API, natural-language rules) and [`shared/nlp-cases.json`](shared/nlp-cases.json) (parser test vectors
every platform must pass).

## Features

- **Today**: date and completion ring, Clear your head ("Sort it"), Top 3, Today's plan, Water, Sleep (the past 7 nights,
  this week's average and the week before), Move, Habits, Reading, Check-in, The List, Streaks, One line a day, **Projects**,
  and custom cards (checklist / counter / number / text that reset daily, weekly or monthly).
- **Arrange Today**: the Arrange button, Fixed (swap) or Floating (free placement, no overlaps), and Reset. Android uses Rearrange.
- **Week**: hour grid; type entries the way you'd say them ("dentist tue 4pm"). Drag events to move them. Overlapping
  events turn red with a "Collision" label, and the Week tab shows a red ▲. Undo with the Undo button or ⌘Z / Ctrl+Z.
- **Projects**: tasks move todo → doing → done; progress and the current task are shown on Today.
- **AI assistant** (Me → Assistant): paste your own **Gemini** key (free from aistudio.google.com) or **Claude** key, and for
  Gemini pick the model (the free-tier Flash models are listed first). Then ask, for example, "create a project with these
  tasks, I'm on the first one". It creates and updates projects and tasks, adds plan items and List items, and the change
  syncs to every device. The key is stored encrypted on the Daylit server; usage counts against your own Google / Anthropic account.
- **Year**, **Notes**, **Me** (8 looks and custom colours, layout, goals, account and sync, backup / restore), **widgets** on every platform.
- **Alarms**: give a plan item an alarm (at the start or minutes before; items without a time ring at 9:00), or type
  "… alarm" / "… alarm 10 min before". Mac and iPhone: system notifications with Done / Snooze. Android: a real alarm (alarm
  sound until you answer, rings on time in battery saver, survives restarts). Windows: an always-on-top alarm window with
  sound while Daylit is running.
- **Sync**: offline-first. Edits save locally at once. When there are local changes they are sent about 2 s later. Otherwise the
  app makes one cheap "anything new?" check per minute and downloads only when something changed elsewhere.
  Merging is per record, so offline edits on different devices combine cleanly.

## Before you build a release: the server address

The apps sync with one built-in Daylit website address. Set yours in all three places:

| App | Where |
|---|---|
| Mac | `mac/project.yml` → `PlannerHubURL` |
| iPhone | `ios/project.yml` → `PlannerHubURL` |
| Android | `android/gradle.properties` → `planner.hubUrl` |
| Windows | `windows/src/sync.rs` → `HUB_URL` |

For development you can override it without editing anything: `PLANNER_HUB_URL=http://localhost:8787` (Mac and Windows environment variable).

## Build

```bash
# macOS (Xcode 16+, brew install xcodegen)
cd mac && ./build.sh            # → mac/build/Planner.app   (./build.sh --test runs the tests first)

# iPhone / iPad (Xcode 16+, brew install xcodegen)
cd ios && xcodegen generate && open Daylit.xcodeproj
#   Run on the simulator, or on your iPhone: Signing & Capabilities → Team → your Apple ID (a free account works;
#   the app then needs re-installing every 7 days). Sharing it with others needs a paid developer account (TestFlight).
#   Releases also carry Daylit-ios-unsigned.ipa: iPhones only install signed apps, so install it with AltStore or
#   Sideloadly (they sign it with your Apple ID) — or build it yourself as above.

# Android (JDK 21, Android SDK)
cd android && ./gradlew testDebugUnitTest assembleRelease
#   → app/build/outputs/apk/release/app-release.apk  (signed with the debug key: add your own keystore before publishing)

# Windows (Rust 1.95+)
cd windows && cargo test
cargo build --release                                  # on Windows → target/release/planner.exe
cargo build --release --target x86_64-pc-windows-gnu   # cross-compile from macOS (brew install mingw-w64)
```

Internal names keep "planner" on purpose (bundle and package IDs, the Xcode product `Planner.app`, data folders),
so existing installs keep their data; people only ever see the name Daylit.

Data locations: Mac `~/Library/Application Support/Planner/`, iPhone the app's own storage, Android app-private storage, Windows `%APPDATA%\Planner\`.
Sign-in tokens live in the Keychain, the Android Keystore, or Windows Credential Manager. Passwords are never stored.

## Release signing (Android)

Without a key of your own, release APKs are signed with the Android SDK's **debug key** (`~/.android/debug.keystore`,
created automatically by the SDK). That's fine for testing, but every machine has a different one, and an APK signed with
another key can't update an installed one. Make your own key **once** and keep it forever:

```bash
cd android
keytool -genkeypair -v -keystore daylit-release.jks -alias daylit -keyalg RSA -keysize 4096 -validity 10000
cp keystore.properties.example keystore.properties     # then put your passwords in it
./gradlew assembleRelease                              # now signed with your key
```

`daylit-release.jks` and `keystore.properties` are git-ignored. Back up both (a password manager or an encrypted drive).
**If you lose the key, you can never ship an update to existing installs.** For Google Play you'd upload an `.aab`
(`./gradlew bundleRelease`) and Play App Signing keeps the final key; this key then becomes your upload key.

## Release

```bash
scripts/package-downloads.sh
# → dist/Daylit-mac.zip, dist/Daylit-android.apk, dist/Daylit-windows.exe
```

On GitHub, create a release with a tag such as `v1.0.0`, paste that version's section of [RELEASE_NOTES.md](RELEASE_NOTES.md),
and attach the three files from `dist/`. Keep these exact file names: then
`https://github.com/<you>/<repo>/releases/latest/download/Daylit-android.apk` (and the same for the other two) always points
to the newest build, and the website can link there.

Notes for users:
- **Mac**: the app is ad-hoc signed (no Apple Developer ID yet). On first open, right-click → Open.
- **Windows**: the exe isn't code-signed, so SmartScreen may warn: More info → Run anyway.
- **Android**: allow "Install unknown apps" for your browser or file manager.
