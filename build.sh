#!/usr/bin/env sh
# Builds the Linux binary. Needs Rust, Node.js and the WebKitGTK headers
# (see README). Pass --bundle to also make .deb and AppImage packages.
set -e
cd "$(dirname "$0")"
[ -d node_modules ] || npm ci
if [ "$1" = "--bundle" ]; then
  npx tauri build --bundles deb,appimage
  echo "Packages: target/release/bundle/"
else
  npx tauri build --no-bundle
  echo "Built: target/release/colormony"
fi
