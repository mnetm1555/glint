#!/bin/bash
# Builds the Fedora package into dist/ on Fedora, or on a Mac that has a Fedora machine:
#   GLINT_RPM_SHELL="command that runs its arguments on Fedora" GLINT_RPM_SHARE="folder both can see" ./rpm.sh
# It needs Rust with the x86_64-unknown-linux-gnu target, cargo-zigbuild, Zig, and rpm-build on Fedora.
set -euo pipefail
cd "$(dirname "$0")"
# Keeps this computer's folder names, and with them the user's name, out of the program.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$HOME=/build"
release=${GLINT_RELEASE:-1}
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# Built against glibc 2.28, so it runs on every current Fedora.
cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.28 --bin glint
work=${GLINT_RPM_SHARE:-target}/rpm
mkdir -p "$work/files" "$work/out" dist
cp target/x86_64-unknown-linux-gnu/release/glint fedora/app.glint.launcher.* assets/glint.png "$work/files/"
cp assets/inter/LICENSE.txt "$work/files/Inter-LICENSE.txt"
cp fedora/glint-launcher.spec "$work/"
work=$(cd "$work" && pwd)
${GLINT_RPM_SHELL:-} rpmbuild -bb --target x86_64 --define "dist %{nil}" --define "glint_version $version" --define "glint_release $release" \
  --define "glint_files $work/files" --define "_rpmdir $work/out" --define "_topdir $work/top" "$work/glint-launcher.spec" >"$work/build.log" 2>&1 || { cat "$work/build.log"; exit 1; }
cp "$work/out/x86_64/glint-launcher-$version-$release.x86_64.rpm" dist/
echo "Built dist/glint-launcher-$version-$release.x86_64.rpm"
