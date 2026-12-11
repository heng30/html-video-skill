//! 渲后自查：把「这条片子有没有毛病」变成一份带秒数的报告，而不是靠人眼逐帧抽。
//!
//! 只做四条最便宜、最能说明问题的检查（对应 dsh-drawai 的 qa.js）：
//!   1. 时长  成片与音轨对不对得上（差超过 0.5s 就是漏渲或拼错；`--mute` 时跳过）
//!   2. 黑场  整段纯黑，通常是某个镜头根本没渲出画面
//!   3. 冻结  画面长时间完全不动，通常是动效没接上 cue
//!   4. 色彩  bt709 三标签有没有真的写进成片（没有就说明 setparams 没生效）
//!
//! 检查失败不让已经渲好的片子作废：带着 warnings 回去，由调用方决定。

use anyhow::Result;
use serde_json::{Value, json};

use super::ffmpeg::{probe_colors, probe_seconds};

const DRIFT_OK: f64 = 0.5;
const FREEZE_SECONDS: f64 = 2.0;

pub fn inspect(
    mp4: &std::path::Path,
    audio: Option<&std::path::Path>,
    // 这些时间窗里的黑场是转场自己造的（fadeblack），不算「镜头没渲出画面」。
    intentional_black: &[(f64, f64)],
) -> Result<Value> {
    let video = probe_seconds(mp4).unwrap_or(-1.0);
    let sound = audio.map(|path| probe_seconds(path).unwrap_or(-1.0));
    let mut warnings = Vec::new();
    if video < 0.0 {
        warnings.push("ffprobe could not read durations".to_string());
    }
    // 静音成片没有音轨可对，时长漂移这一条直接跳过。
    if let Some(sound) = sound {
        if sound < 0.0 {
            warnings.push("ffprobe could not read durations".to_string());
        } else if (video - sound).abs() > DRIFT_OK {
            warnings.push(format!(
                "video {video:.2}s differs from audio {sound:.2}s by more than {DRIFT_OK}s"
            ));
        }
    }

    // -v error 会把 blackdetect/freezedetect 的日志一起吞掉，这里单独开 info
    // 抓 stderr，不写盘：这两条检查的输出本来就只有几行。
    let scan = std::process::Command::new("ffmpeg")
        .args(["-hide_banner", "-nostdin", "-v", "info", "-i"])
        .arg(mp4)
        .args([
            "-an",
            "-vf",
            &format!("blackdetect=d=0.10:pix_th=0.10,freezedetect=n=-55dB:d={FREEZE_SECONDS}"),
            "-f",
            "null",
            "-",
        ])
        .output()?;
    let log = String::from_utf8_lossy(&scan.stderr);

    let blacks: Vec<Value> = log
        .lines()
        .filter_map(|line| {
            let rest = line.split("black_start:").nth(1)?;
            let mut parts = rest.split_whitespace();
            let start: f64 = parts.next()?.parse().ok()?;
            let end: f64 = parts
                .next()?
                .trim_start_matches("black_end:")
                .parse()
                .ok()?;
            // fadeblack 这类转场本来就经过黑场，别把它算成「镜头没渲出画面」。
            let expected = intentional_black
                .iter()
                .any(|(from, to)| start >= *from && end <= *to);
            (!expected).then(|| json!({ "from": start, "to": end }))
        })
        .collect();
    if !blacks.is_empty() {
        warnings.push(format!(
            "{} black segment(s) in the film, a shot probably rendered nothing",
            blacks.len()
        ));
    }

    let freezes: Vec<Value> = log
        .lines()
        .filter_map(|line| {
            let rest = line.split("freeze_start:").nth(1)?;
            let start: f64 = rest.split_whitespace().next()?.parse().ok()?;
            Some(json!({ "from": start }))
        })
        .collect();
    if !freezes.is_empty() {
        warnings.push(format!(
            "{} freeze of {FREEZE_SECONDS}s or longer, check that the cues actually animate",
            freezes.len()
        ));
    }

    let colors = probe_colors(mp4);
    let missing: Vec<&str> = ["color_space", "color_primaries", "color_transfer"]
        .into_iter()
        .filter(|key| colors[*key].as_str() != Some("bt709"))
        .collect();
    if !missing.is_empty() {
        warnings.push(format!(
            "colour tags not tagged as bt709: {missing:?} (setparams did not reach the film)"
        ));
    }

    Ok(json!({
        "ok": warnings.is_empty(),
        "video_seconds": (video * 1000.0).round() / 1000.0,
        "audio_seconds": sound.map(|sound| (sound * 1000.0).round() / 1000.0),
        "black": blacks,
        "freeze": freezes,
        "color": colors,
        "warnings": warnings,
    }))
}
