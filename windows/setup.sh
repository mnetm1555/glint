#!/bin/sh
# Builds dist/Glint-Setup.exe from dist/Glint.exe. Needs NSIS (makensis); run windows.sh first.
set -e
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
makensis -V2 "-DVERSION=$version" "-DEXE=$PWD/dist/Glint.exe" "-DICON=$PWD/assets/glint.ico" "-DLICENSES=$PWD/THIRD-PARTY-LICENSES.txt" "-DOUT=$PWD/dist/Glint-Setup.exe" windows/setup.nsi
echo "Built dist/Glint-Setup.exe"
