#!/usr/bin/env python3
"""检查 motion.html 的红笔标记：圆圈是否闭合、下划线是否压字。

用法：
    python3 template/motion-mark-audit.py <slug> [--chrome-path PATH]

脚本会在 <slug> 下生成临时审计页，用 headless 浏览器逐个镜头 seek 到落定状态，
量出每个 .mk / [data-mark] 标记的文字墨迹框和 SVG 描边框：
- 圆圈（ellipse/circle，或带 Z / 首尾相接的 path）：必须画完（stroke-dashoffset≈0，
  stroke-dasharray:none，且 path 几何闭合）；
- 下划线（path）：描边可见上沿必须在文字墨迹底边以下至少 2px，否则报压字。

退出码 0 = 全部通过；非 0 = 有问题，看 JSON 里的 shot/cue/text/type。
"""
import argparse
import glob
import html
import json
import os
import re
import shutil
import subprocess
import sys


def find_chrome(explicit):
    candidates = []
    if explicit:
        candidates.append(explicit)
    env = os.environ.get("CHROME_PATH")
    if env:
        candidates.append(env)
    for name in ("chromium", "chromium-browser", "google-chrome", "google-chrome-stable", "brave", "brave-browser"):
        p = shutil.which(name)
        if p:
            candidates.append(p)
    candidates += glob.glob("/nix/store/*brave*/bin/brave")
    candidates += glob.glob("/nix/store/*chromium*/bin/chromium")
    for p in candidates:
        if p and os.path.isfile(p) and os.access(p, os.X_OK):
            return p
    raise SystemExit("no Chromium/Chrome found; set CHROME_PATH or pass --chrome-path")


def build_audit_html(slug, starts, shots):
    src_path = os.path.join(slug, "motion.html")
    src = open(src_path, encoding="utf-8").read()
    snippet = r"""
function __markAuditRun() {
  const out = { ok: true, marks: 0, issues: [] };
  const starts = __STARTS__;
  const shots = __SHOTS__;
  const total = starts[starts.length - 1] + 2500;
  const canvas = document.createElement('canvas').getContext('2d');

  const push = (shot, cue, global, text, type, detail) => {
    out.ok = false;
    out.issues.push({ shot: shot + 1, cue, global, text, type, detail });
  };

  for (let i = 0; i < SCENES.length && i < shots.length; i++) {
    const s = shots[i];
    const base = starts[s.from - 1];
    const cues = starts.slice(s.from - 1, s.to).map(ms => (ms - base) / 1000 + 0.2);
    const end = (i + 1 < shots.length ? starts[shots[i + 1].from - 1] - 200 : total);
    const dur = (end - (base - 200)) / 1000;
    window.__hv.select(i, dur, cues);
    const root = document.querySelectorAll('#shots .shot')[i];
    const scene = root.querySelector('.scene');
    const items = [];
    const seen = new Set();
    const addItem = (node, svg, tn) => {
      if (!node || seen.has(node)) return;
      seen.add(node);
      items.push({ node, svg, tn: tn || null });
    };
    for (const node of root.querySelectorAll('.mk, [data-mark]')) {
      const svg = node.matches('svg') ? node : (node.querySelector('svg.redraw') || node.querySelector('svg'));
      const tn = [...node.childNodes].find(n => n.nodeType === 3 && n.textContent.trim());
      addItem(node, svg, tn);
    }
    for (const el of root.querySelectorAll('svg.redraw, svg.overlay, .redraw')) {
      if (el.closest('.mk, [data-mark]')) continue;
      if (el.matches('svg.redraw, svg.overlay')) {
        addItem(el, el, null);
      } else if (!el.closest('svg.redraw, svg.overlay')) {
        addItem(el, el, null);
      }
    }
    for (const item of items) {
      const node = item.node, svg = item.svg, tn = item.tn;
      if (!svg) continue;
      const shapes = svg.matches('path, ellipse, circle, line, polyline, polygon, rect')
        ? [svg]
        : [...svg.querySelectorAll('path, ellipse, circle, line, polyline, polygon, rect')];
      if (!shapes.length) continue;
      const shapeCue = shapes.map(el => el.dataset && el.dataset.cue).find(Boolean);
      const cue = parseInt(svg.dataset.cue || node.dataset.cue || shapeCue || '1', 10);
      if (!cue || cue < 1 || cue > cues.length) {
        push(i, cue || 0, s.from + Math.max(0, (cue || 1) - 1), '', 'bad_cue', 'mark cue is outside this shot');
        continue;
      }
      const cueAt = cues[cue - 1];
      const drawDur = parseFloat(svg.dataset.dur || node.dataset.dur || '1.15');
      if (cueAt + drawDur > dur + 0.02) {
        push(i, cue, s.from + cue - 1, tn ? tn.textContent.trim() : '', 'mark_draw_exceeds_shot',
          `cue ${cueAt.toFixed(2)}s + dur ${drawDur}s exceeds shot duration ${dur.toFixed(2)}s`);
      }
      // 落定状态统一看镜头末尾，避免 cue 估算/手动 paint 漏检
      const settle = Math.max(0, dur - 0.02);
      window.__hv.seek(settle);
      if (scene) scene.style.transform = 'none';

      const text = tn ? tn.textContent.trim() : '';
      const global = s.from + cue - 1;
      out.marks++;

      const forced = node.dataset.mark || svg.dataset.mark || '';
      const tag = el => el.tagName.toLowerCase();
      const pathClosed = el => {
        if (el.matches('ellipse, circle')) return true;
        if (tag(el) !== 'path') return false;
        const d = el.getAttribute('d') || '';
        if (/[zZ]\s*$/.test(d)) return true;
        try {
          const len = el.getTotalLength();
          if (!(len > 0)) return false;
          const a = el.getPointAtLength(0);
          const b = el.getPointAtLength(len);
          return Math.hypot(b.x - a.x, b.y - a.y) <= Math.max(3, len * 0.025);
        } catch (e) {
          return false;
        }
      };
      const hasRing = shapes.some(el => el.matches('ellipse, circle'));
      const kind = forced === 'circle' || forced === 'underline'
        ? forced
        : (hasRing || (shapes.every(el => pathClosed(el)) && text) ? 'circle' : 'underline');

      // 圆圈：几何闭合 + 描完 + 无接缝
      if (kind === 'circle') {
        for (const el of shapes) {
          const cs = getComputedStyle(el);
          const offRaw = el.style.strokeDashoffset || cs.strokeDashoffset || '0';
          const off = parseFloat(offRaw);
          const dashRaw = el.style.strokeDasharray || cs.strokeDasharray || 'none';
          if (Number.isFinite(off) && off > 0.02) {
            push(i, cue, global, text, 'circle_not_closed', `stroke-dashoffset=${offRaw} (>0.02), the ring is not fully drawn`);
          }
          if (dashRaw && dashRaw !== 'none' && !/^0(px)?$/.test(dashRaw.trim())) {
            push(i, cue, global, text, 'circle_seam_gap', `stroke-dasharray=${dashRaw} at settle; set to none at p>=0.999`);
          }
          if (!pathClosed(el)) {
            push(i, cue, global, text, 'circle_path_not_closed', 'path circle has no Z and start/end points do not meet');
          }
        }
      }

      // 下划线：描边上沿在文字墨迹底边以下，不压字
      if (kind === 'underline') {
        if (!tn) continue;
        const range = document.createRange();
        range.selectNodeContents(tn);
        const rect = range.getBoundingClientRect();
        const mkStyle = getComputedStyle(node);
        canvas.font = `${mkStyle.fontStyle} ${mkStyle.fontWeight} ${mkStyle.fontSize} ${mkStyle.fontFamily}`;
        const m = canvas.measureText(tn.textContent);
        const fontAsc = m.fontBoundingBoxAscent || m.actualBoundingBoxAscent || 0;
        const fontDesc = m.fontBoundingBoxDescent || m.actualBoundingBoxDescent || 0;
        const inkAsc = m.actualBoundingBoxAscent || fontAsc;
        const inkDesc = m.actualBoundingBoxDescent || fontDesc;
        let lineHeight = parseFloat(mkStyle.lineHeight);
        if (!Number.isFinite(lineHeight)) lineHeight = fontAsc + fontDesc;
        const halfLead = (lineHeight - (fontAsc + fontDesc)) / 2;
        const baseline = rect.top + halfLead + fontAsc;
        const inkBottom = baseline + inkDesc;
        for (const el of shapes) {
          const r = el.getBoundingClientRect();
          const sw = parseFloat(getComputedStyle(el).strokeWidth || '4') || 0;
          const strokeTop = r.top - sw / 2;
          if (strokeTop < inkBottom + 1.5) {
            const overlap = (inkBottom + 1.5 - strokeTop);
            push(i, cue, global, text, 'underline_overlaps_text',
              `stroke top is ${overlap.toFixed(1)}px above the glyph bottom`);
          }
        }
      }
      if (scene) scene.style.transform = '';
    }
  }
  const pre = document.createElement('pre');
  pre.id = '__mark_audit_out';
  pre.textContent = JSON.stringify(out);
  document.body.appendChild(pre);
}
document.fonts.ready.then(() => setTimeout(__markAuditRun, 150));
"""
    snippet = snippet.replace("__STARTS__", json.dumps(starts)).replace("__SHOTS__", json.dumps(shots))
    idx = src.rfind("</script>")
    if idx < 0:
        raise SystemExit("motion.html has no closing </script>")
    return src[:idx] + snippet + src[idx:]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("slug")
    ap.add_argument("--chrome-path")
    args = ap.parse_args()
    slug = os.path.abspath(args.slug)
    tl = json.load(open(os.path.join(slug, "voice/timeline.json"), encoding="utf-8"))
    starts = [s["start_ms"] for s in tl["sentences"]]
    shots = json.load(open(os.path.join(slug, "shots.json"), encoding="utf-8"))["shots"]
    if len(shots) == 0:
        raise SystemExit("shots.json has no shots")
    if shots[-1]["to"] != len(starts):
        raise SystemExit(f"shots.json covers {shots[-1]['to']} sentences, timeline has {len(starts)}")
    chrome = find_chrome(args.chrome_path)
    audit_path = os.path.join(slug, ".motion-mark-audit.html")
    try:
        open(audit_path, "w", encoding="utf-8").write(build_audit_html(slug, starts, shots))
        cmd = [
            chrome, "--headless=new", "--no-sandbox", "--disable-gpu",
            "--virtual-time-budget=9000", "--dump-dom",
            "file://" + audit_path,
        ]
        res = subprocess.run(cmd, capture_output=True, text=True, timeout=180)
        dom = res.stdout
        m = re.search(r'<pre id="__mark_audit_out">(.*?)</pre>', dom, re.S)
        if not m:
            print(dom[-2000:], file=sys.stderr)
            raise SystemExit("audit page produced no report (page JS error or Chrome failed)")
        report = json.loads(html.unescape(m.group(1)))
        print(json.dumps(report, ensure_ascii=False, indent=2))
        sys.exit(0 if report.get("ok") else 1)
    finally:
        try:
            os.remove(audit_path)
        except OSError:
            pass


if __name__ == "__main__":
    main()
