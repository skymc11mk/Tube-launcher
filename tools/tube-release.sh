#!/usr/bin/env bash
# Tube Launcher: wait for the build of the latest pushed commit, then put every APK in a GitHub release.
# Usage (in Termux, after git push):  bash ~/Tube-launcher/tools/tube-release.sh v1.0.1
REPO=skymc11mk/Tube-launcher
TAG=${1:-v1.0.1}
VER=${TAG#v}
SHA=$(git -C ~/Tube-launcher rev-parse HEAD)
echo "Waiting for the build of ${SHA:0:7} ..."
RUN=""
for i in $(seq 1 60); do
  RUN=$(gh run list -R $REPO -w android -c "$SHA" -L1 --json databaseId -q '.[0].databaseId' 2>/dev/null)
  [ -n "$RUN" ] && break
  sleep 10
done
[ -n "$RUN" ] || { echo "No build found for this commit. Did you push?"; exit 1; }
while true; do
  S=$(gh run view "$RUN" -R $REPO --json status,conclusion -q '.status+" "+.conclusion' 2>/dev/null)
  echo "build: $S"
  case "$S" in
    completed\ success) break ;;
    completed*) echo "The build did not succeed: https://github.com/$REPO/actions/runs/$RUN"; exit 1 ;;
  esac
  sleep 30
done
rm -rf ~/tube-dl ~/tube-rel; mkdir -p ~/tube-rel
for abi in arm64-v8a armeabi-v7a x86 x86_64; do
  ok=""
  for i in 1 2 3 4 5 6 7 8; do
    rm -rf ~/tube-dl/$abi
    gh run download "$RUN" -R $REPO -D ~/tube-dl/$abi -n tube-launcher-apk-$abi && ok=1 && break
    echo "retry download $abi $i"; sleep 5
  done
  f=$(find ~/tube-dl/$abi -name '*.apk' 2>/dev/null | head -1)
  [ -n "$f" ] && cp "$f" ~/tube-rel/Tube-Launcher-$VER-$abi.apk || echo "MISSING: $abi"
done
ls -la ~/tube-rel
cat > ~/tube-notes.md <<N
## Tube Launcher $VER

A Minecraft: Java Edition launcher for Android, native (no Java virtual machine, no OpenGL translation). Built on the open source Starling and Horizon projects (MIT).

**Which file?** Most phones: arm64-v8a. Older 32-bit phones: armeabi-v7a. x86 and x86_64 are for emulators and Intel devices.

**Fixed in $VER**
- Importing mods, modpacks and packs failed with "Cross-device link (os error 18)"
- Downloaded APK files and the shared folder are now named Tube Launcher (the folder on your phone is TubeLauncher)

**Added in $VER**
- Version number shown in the launcher

**Known problems**
- Data packs with custom blocks can crash the game when you enter a world (being investigated)
- Microsoft sign-in from the launcher can fail; signing in from inside the game works
- Native (code) mods need a build for your exact version and may not install
- English interface only
- To see the game folder in a file manager, allow "All files access" for Tube Launcher in Android settings

Needs your own copy of Minecraft: Java Edition. Not an official Minecraft product.

Discord: https://discord.gg/azyT6dNJb
N
gh release create "$TAG" -R $REPO --title "Tube Launcher $VER" --notes-file ~/tube-notes.md || echo "(release exists, uploading)"
for f in ~/tube-rel/*.apk; do
  for i in 1 2 3 4 5 6 7 8; do
    gh release upload "$TAG" "$f" --clobber -R $REPO && break
    echo "retry upload $i $f"; sleep 5
  done
done
gh release view "$TAG" -R $REPO --json assets -q '.assets[].name'
echo "Done: https://github.com/$REPO/releases/tag/$TAG"
