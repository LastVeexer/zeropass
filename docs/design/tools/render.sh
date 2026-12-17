#!/bin/bash
# render.sh <docs/design/mockups> : writes ../snapshots/*.png
cd "$1"
mkdir -p ../snapshots
for f in *.html; do
  n="${f%.html}"
  case "$n" in
    10*) size="390,844";;
    00-design-system) size="1280,1790";;
    *) size="1440,900";;
  esac
  google-chrome --headless=new --no-sandbox --disable-gpu --hide-scrollbars --force-device-scale-factor=2 \
    --window-size=$size --screenshot="../snapshots/$n.png" "file://$PWD/$f" >/dev/null 2>&1
  echo "$n $size"
done
