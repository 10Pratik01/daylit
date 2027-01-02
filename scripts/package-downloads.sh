#!/bin/sh
# Collects the latest builds into apps/dist/ with stable names (attach these to a GitHub Release),
# and, when the website repo sits next to this one (../website), copies them into its public/downloads/ with manifest.json.
# Build first: mac/build.sh · (cd android && ./gradlew assembleRelease) · (cd windows && cargo build --release --target x86_64-pc-windows-gnu)
# Optional: RELEASE_BASE=https://github.com/OWNER/REPO/releases/latest/download makes the website link to the GitHub Release
# instead of serving the files itself (then the binaries need not be deployed with the website).
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
DIST="$ROOT/dist"
mkdir -p "$DIST"
MAC="$ROOT/mac/build/Planner.app"
APK="$ROOT/android/app/build/outputs/apk/release/app-release.apk"
EXE="$ROOT/windows/target/x86_64-pc-windows-gnu/release/planner.exe"
# The Xcode product is Planner.app (internal name); users get it as Daylit.app.
if [ -d "$MAC" ]; then
  T=$(mktemp -d); ditto "$MAC" "$T/Daylit.app"
  codesign --verify --deep --strict "$T/Daylit.app" || { echo "Daylit.app signature is invalid; rebuild with mac/build.sh" >&2; exit 1; }
  rm -f "$DIST/Daylit-mac.zip"; ditto -c -k --keepParent "$T/Daylit.app" "$DIST/Daylit-mac.zip"; rm -rf "$T"
fi
[ -f "$APK" ] && cp "$APK" "$DIST/Daylit-android.apk"
[ -f "$EXE" ] && cp "$EXE" "$DIST/Daylit-windows.exe"
# iPhone: an unsigned .ipa (build: cd ios && xcodegen generate && xcodebuild -project Daylit.xcodeproj -scheme Daylit
#   -configuration Release -sdk iphoneos -derivedDataPath build/dd CODE_SIGNING_ALLOWED=NO build).
# iPhones only install signed apps: sideload it with AltStore / Sideloadly (they sign it with your Apple ID), or build from Xcode.
IOS="$ROOT/ios/build/dd/Build/Products/Release-iphoneos/Daylit.app"
if [ -d "$IOS" ]; then
  T=$(mktemp -d); mkdir "$T/Payload"; ditto "$IOS" "$T/Payload/Daylit.app"
  rm -f "$DIST/Daylit-ios-unsigned.ipa"; (cd "$T" && zip -qry "$DIST/Daylit-ios-unsigned.ipa" Payload); rm -rf "$T"
fi
manifest() {
  node -e '
const fs = require("fs"), path = require("path"), [dir, out, base] = process.argv.slice(1);
const files = { mac: "Daylit-mac.zip", windows: "Daylit-windows.exe", android: "Daylit-android.apk" };
const m = {};
for (const [k, f] of Object.entries(files)) {
  const p = path.join(dir, f);
  if (fs.existsSync(p)) { const s = fs.statSync(p); m[k] = { file: f, bytes: s.size, built: s.mtime.toLocaleDateString("en-CA"), ...(base ? { url: base.replace(/\/$/, "") + "/" + f } : {}) }; }
}
fs.writeFileSync(path.join(out, "manifest.json"), JSON.stringify(m, null, 2) + "\n");
console.log(out, m);
' "$DIST" "$1" "${RELEASE_BASE:-}"
}
manifest "$DIST"
SITE="$ROOT/../website/public/downloads"
if [ -d "$ROOT/../website/public" ]; then
  mkdir -p "$SITE"
  if [ -n "${RELEASE_BASE:-}" ]; then rm -f "$SITE"/Daylit-* "$SITE"/Planner-*; else cp "$DIST"/Daylit-mac.zip "$DIST"/Daylit-android.apk "$DIST"/Daylit-windows.exe "$SITE"/ 2>/dev/null || true; fi
  manifest "$SITE"
fi
