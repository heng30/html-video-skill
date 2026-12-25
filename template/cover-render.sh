#!/usr/bin/env bash
# 封面渲染：把 <slug>/cover.html 输出为 16:9、4:3、3:4 三张 PNG
#   template/cover-render.sh <slug>
set -euo pipefail
SLUG="${1:?usage: cover-render.sh <slug>}"
SLUG="$(cd "$SLUG" && pwd)"
HTML="$SLUG/cover.html"
[ -f "$HTML" ] || { echo "missing $HTML" >&2; exit 1; }
BROWSER="${CHROME_PATH:-$(command -v chromium || command -v chromium-browser || command -v google-chrome || command -v brave || true)}"
[ -n "$BROWSER" ] && [ -x "$BROWSER" ] || { echo "找不到 Chromium/Chrome；请设置 CHROME_PATH" >&2; exit 1; }
declare -a SIZES=("16x9:1920:1080" "4x3:1600:1200" "3x4:1080:1440")
for item in "${SIZES[@]}"; do
  IFS=: read -r ratio w h <<< "$item"
  "$BROWSER" --headless --no-sandbox --disable-gpu --hide-scrollbars \
    --window-size="$w,$h" --screenshot="$SLUG/cover-$ratio.png" \
    "file://$HTML?ratio=$ratio" >/dev/null 2>&1
  echo "cover-$ratio.png ${w}x${h}"
done
