#!/usr/bin/env bash
# 动效版一键重建：motion.html + shots.json + voice/timeline.json → final-dyn.mp4（烧好字幕）
#
#   ./motion-build.sh          # 全量重渲 + 重烧字幕
#   ./motion-build.sh 12 15    # 只重渲这两个镜头（1 起），其余复用 .motion/shot-NN.mp4
#
# 依赖：html-video-toolbox 在 PATH、ffmpeg、CHROME_PATH 指向 chromium。
set -euo pipefail
cd "$(dirname "$0")"

HV="${HV:-html-video-toolbox}"
export CHROME_PATH="${CHROME_PATH:-$(command -v chromium)}"

if [ "$#" -gt 0 ]; then
  ONLY="--only $(IFS=,; echo "$*") --force"
else
  ONLY="--force"
fi

echo "== 渲染动效镜头 =="
$HV motion . $ONLY --out .motion/final-dyn-nosub.mp4

echo "== final.srt → final.ass =="
[ -f final.srt ] || cp subs/final.srt final.srt
python3 - <<'EOF'
import re
FONT_SIZE = 80
MARGIN_V = 30
src = open('final.srt', encoding='utf-8').read()

def conv(t):
    h, m, s, ms = re.match(r'(\d+):(\d+):(\d+),(\d+)', t).groups()
    return f"{int(h)}:{int(m):02d}:{int(s):02d}.{int(ms) // 10:02d}"

ev = []
for blk in re.split(r'\n\s*\n', src.strip()):
    lines = [l.strip() for l in blk.strip().splitlines() if l.strip()]
    ti = next((i for i, l in enumerate(lines) if '-->' in l), None)
    if ti is None:
        continue
    a, b = re.search(r'(\S+)\s*-->\s*(\S+)', lines[ti]).groups()
    text = r'\N'.join(lines[ti + 1:]) or lines[ti]
    ev.append(f"Dialogue: 0,{conv(a)},{conv(b)},Default,,0,0,0,,{text}")

header = f"""[Script Info]
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080
WrapStyle: 0
ScaledBorderAndShadow: yes
YCbCr Matrix: TV.709

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Noto Sans CJK SC,{FONT_SIZE},&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,3,0,2,16,16,{MARGIN_V},1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
"""
open('final.ass', 'w', encoding='utf-8').write(header + '\n'.join(ev) + '\n')
print(len(ev), 'subtitle events')
EOF

echo "== 烧字幕 =="
ffmpeg -hide_banner -nostdin -y -i .motion/final-dyn-nosub.mp4 \
  -vf "subtitles=final.ass:fontsdir=fonts" \
  -c:a copy -c:v libx264 -crf 21 -preset medium -pix_fmt yuv420p .burning.mp4
mv .burning.mp4 final-dyn.mp4

echo "== 完成：final-dyn.mp4（无字幕母版 .motion/final-dyn-nosub.mp4）=="
