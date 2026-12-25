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
echo "Built $(pwd)/build/Planner.app — drag it into /Applications, open it once, then add widgets from the desktop."
