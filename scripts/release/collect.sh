#!/bin/sh
# Gathers what a release holds into dist-release/: signed packages, antrod, icon, update manifest
# and checksums. Run after the bundle and antrod builds. Usage: collect.sh vX.Y.Z
set -eu
tag=${1:?usage: collect.sh vX.Y.Z}
version=${tag#v}
cd "$(dirname "$0")/../.."
out=dist-release
rm -rf "$out"
mkdir -p "$out/antrod"
bundle=src-tauri/target/release/bundle
for f in "$bundle/deb/Antro_${version}_amd64.deb" "$bundle/appimage/Antro_${version}_amd64.AppImage"; do
    cp "$f" "$f.sig" "$out/"
done
cp src-tauri/target/server/build/release/antrod scripts/server/antrod.service "$out/antrod/"
tar -czf "$out/antrod_${version}_linux_amd64.tar.gz" -C "$out/antrod" antrod antrod.service
rm -r "$out/antrod"
cp "src-tauri/icons/128x128@2x.png" "$out/antro.png"
node scripts/release/latest-json.mjs "$out" "$tag"
(cd "$out" && sha256sum -- *.deb *.AppImage *.tar.gz antro.png >checksums.txt)
