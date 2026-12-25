#!/bin/bash
# Builds a Release Planner.app into mac/build/. Usage: ./build.sh  (add --test to run tests first)
set -euo pipefail
cd "$(dirname "$0")"
xcodegen generate >/dev/null
if [[ "${1:-}" == "--test" ]]; then
  xcodebuild -project Planner.xcodeproj -scheme Planner -destination 'platform=macOS' test | grep -E "Test Case|\*\* " || true
fi
xcodebuild -project Planner.xcodeproj -scheme Planner -configuration Release -derivedDataPath build/dd build | grep -E "error|\*\* " || true
rm -rf build/Planner.app
cp -R build/dd/Build/Products/Release/Planner.app build/
# Ad-hoc sign once more here, after Xcode has finished writing the bundle (its own post-build signing can race the
# Info.plist step), widget first, then the app. A sandboxed app with a broken seal is killed at launch.
codesign --force --sign - --entitlements Widgets/Widgets.entitlements build/Planner.app/Contents/PlugIns/PlannerWidgets.appex
codesign --force --sign - --entitlements Planner/Planner.entitlements build/Planner.app
codesign --verify --deep --strict build/Planner.app || { echo "Code signature check failed" >&2; exit 1; }
echo "Built $(pwd)/build/Planner.app — drag it into /Applications, open it once, then add widgets from the desktop."
