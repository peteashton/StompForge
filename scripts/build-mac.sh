#!/bin/bash
# Builds, signs and notarises the macOS disk image on your own Mac, the same
# way the release workflow does, for when GitHub's Mac runners are busy.
#
# Needs: Xcode command line tools, Rust (rustup), and your "Developer ID
# Application" certificate in your login keychain (it is there if you have
# ever exported it from this Mac).
#
# Notarising needs these three set (an app-specific password, not your Apple
# ID password; make one at appleid.apple.com). Leave them out for a build
# that is signed but not notarised:
#   export APPLE_ID=you@example.com
#   export APPLE_TEAM_ID=ABCDE12345
#   export APPLE_APP_PASSWORD=xxxx-xxxx-xxxx-xxxx
#
# Run from the top of the repository:  scripts/build-mac.sh
# The result is out/StompForge-VERSION-macos.dmg
set -euo pipefail
cd "$(dirname "$0")/.."

BUNDLE_ID=com.hackingandmaking.StompForge
V=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
APP=StompForge.app
DMG="out/StompForge-$V-macos.dmg"

rustup target add x86_64-apple-darwin aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
mkdir -p target/universal
lipo -create -output target/universal/stompforge \
  target/x86_64-apple-darwin/release/stompforge target/aarch64-apple-darwin/release/stompforge

rm -rf "$APP" icon.iconset dmg out
mkdir -p $APP/Contents/MacOS $APP/Contents/Resources icon.iconset dmg out
cp target/universal/stompforge $APP/Contents/MacOS/StompForge
for s in 16 32 128 256 512; do
  sips -z $s $s assets/icon/stompforge-1024.png --out icon.iconset/icon_${s}x${s}.png >/dev/null
  sips -z $((s*2)) $((s*2)) assets/icon/stompforge-1024.png --out icon.iconset/icon_${s}x${s}@2x.png >/dev/null
done
iconutil -c icns icon.iconset -o $APP/Contents/Resources/StompForge.icns
sed -e "s/@BUNDLE_ID@/$BUNDLE_ID/g" -e "s/@VERSION@/$V/g" assets/macos/Info.plist.in > $APP/Contents/Info.plist

ID=$(security find-identity -v -p codesigning | grep "Developer ID Application" | head -1 | sed -E 's/.*"(.*)".*/\1/' || true)
NOTARISE=no
if [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ] && [ -n "${APPLE_APP_PASSWORD:-}" ]; then NOTARISE=yes; fi
notarise() {
  xcrun notarytool submit "$1" --apple-id "$APPLE_ID" --password "$APPLE_APP_PASSWORD" --team-id "$APPLE_TEAM_ID" --wait
}

if [ -z "$ID" ]; then
  echo "No Developer ID Application certificate found: using an ad-hoc signature."
  codesign --force --deep --sign - $APP
  NOTARISE=no
else
  echo "Signing as: $ID"
  codesign --force --options runtime --timestamp --sign "$ID" $APP
  codesign --verify --strict --verbose=2 $APP
  if [ $NOTARISE = yes ]; then
    ditto -c -k --keepParent $APP app.zip
    notarise app.zip
    xcrun stapler staple $APP
    rm -f app.zip
  fi
fi

cp -R $APP dmg/
ln -s /Applications dmg/Applications
hdiutil create -volname StompForge -srcfolder dmg -ov -format UDZO "$DMG"
if [ -n "$ID" ]; then
  codesign --force --timestamp --sign "$ID" "$DMG"
  if [ $NOTARISE = yes ]; then
    notarise "$DMG"
    xcrun stapler staple "$DMG"
  fi
fi
rm -rf dmg icon.iconset
echo
echo "Made $DMG"
[ $NOTARISE = yes ] || echo "(Not notarised: macOS will warn people who download it.)"
