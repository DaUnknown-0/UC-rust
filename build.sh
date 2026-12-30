#!/bin/bash
# build.sh: everything of this repository, result in out/ (loose files) and out/mods/UnknownsCollection-rust.zip (what a release carries).
# Needed: Rust with the target i686-pc-windows-msvc, the MSVC build tools, the .NET SDK 8, Python 3. The Other Roles is fetched from its release page.
set -e
cd "$(dirname "$0")"
mkdir -p out/native lib
[ -f lib/TheOtherRoles.dll ] || curl -fL --retry 3 -o lib/TheOtherRoles.dll https://github.com/TheOtherRolesAU/TheOtherRoles/releases/download/v4.8.0/TheOtherRoles.dll
# without the number of the commit in it the switch and the host are the same bytes in every repository
for p in loader/switch loader/host loader/mods/UnknownsCollection; do dotnet build "$p" -c Release -p:AmongUsLatest=C:/nonexistent -p:IncludeSourceRevisionInInformationalVersion=false -v q; done
bash tools/cargo.sh build --release -p dll-uc
cp loader/host/bin/Release/net6.0/TorRustHost.dll loader/mods/UnknownsCollection/bin/Release/net6.0/UnknownsCollection.dll out/
cp target/i686-pc-windows-msvc/release/uc.dll out/native/
echo release > out/native/profile.txt
python tools/package.py --mods
