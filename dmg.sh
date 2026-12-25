#!/bin/bash
# Builds dist/Glint.dmg from dist/Glint.app, with a shortcut to Applications to drag it onto. Run bundle.sh first.
set -euo pipefail
cd "$(dirname "$0")"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
ditto dist/Glint.app "$stage/Glint.app"
ln -s /Applications "$stage/Applications"
hdiutil create -quiet -ov -volname Glint -srcfolder "$stage" -format ULMO dist/Glint.dmg
echo "Built dist/Glint.dmg"
