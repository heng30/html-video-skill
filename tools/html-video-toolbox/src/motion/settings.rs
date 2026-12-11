//! 渲染规格：把「这一帧怎么变成文件」从散落的默认值收成一份可校验、可记录的数据。
//!
//! 越界的值不静默接受：夹到边界，并把原因写进 warnings，由调用方决定提示还是拒渲
//! （照 dsh-drawai 的 render-settings.js）。`--crf 60` 一类的手滑在这里就变成一条提示，
//! 而不是渲完一版才发现画质糊成一团。

use super::{Args, HEIGHT, WIDTH};

/// libx264 认的预设名，写错时在这里拦下，别等 ffmpeg 在最后一代报错。
const PRESETS: [&str; 9] = [
    "ultrafast",
    "superfast",
    "veryfast",
    "faster",
    "fast",
    "medium",
    "slow",
    "slower",
    "veryslow",
];

const FPS_RANGE: (u32, u32) = (10, 60);
const CRF_RANGE: (u32, u32) = (10, 30);
const FADE_RANGE: (f64, f64) = (0.0, 2.0);
const SCALE_RANGE: (u32, u32) = (1, 3);
/// ffmpeg xfade 认的转场名，写错在这里拦下，别等拼接时才崩。
/// ffmpeg xfade 认的转场名，写错在这里拦下，别等拼接时才崩。
/// 选定的是「形状明确、首尾帧不糊」的一批，纯滤镜玩具（如 `custom`）故意不给。
const TRANSITIONS: [&str; 30] = [
    "fade",
    "fadeblack",
    "fadewhite",
    "fadegrays",
    "dissolve",
    "distance",
    "pixelize",
    "hblur",
    "radial",
    "wipeleft",
    "wiperight",
    "wipeup",
    "wipedown",
    "slideleft",
    "slideright",
    "slideup",
    "slidedown",
    "smoothleft",
    "smoothright",
    "smoothup",
    "smoothdown",
    "circleopen",
    "circleclose",
    "circlecrop",
    "rectcrop",
    "horzopen",
    "vertopen",
    "squeezeh",
    "squeezev",
    "hlwind",
];

/// 名字是否合法（`shots.json` 里的逐镜头转场也走这一份白名单）。
pub fn is_transition(name: &str) -> bool {
    TRANSITIONS.contains(&name)
}

pub struct Settings {
    pub fps: u32,
    pub crf: u32,
    pub preset: String,
    pub fade: f64,
    /// 镜头之间的转场名（ffmpeg xfade），fade 之外的名字同样按整片统一。
    pub transition: String,
    /// 超采样倍数：1 = 直接出成片尺寸，2 = 渲成两倍再 lanczos 缩回。
    pub scale: u32,
    pub preview: bool,
    pub warnings: Vec<String>,
}

impl Settings {
    pub fn resolve(args: &Args) -> Self {
        let mut warnings = Vec::new();
        let fps = clamp_int(args.fps, FPS_RANGE, "fps", &mut warnings);
        let crf = clamp_int(args.crf, CRF_RANGE, "crf", &mut warnings);
        let fade = clamp_float(args.fade, FADE_RANGE, "fade", &mut warnings);
        // 预览只看构图，永远按 1× 渲，超采样留给成片。
        let scale = if args.preview {
            1
        } else {
            clamp_int(args.scale, SCALE_RANGE, "scale", &mut warnings)
        };
        let transition = if is_transition(&args.transition) {
            args.transition.clone()
        } else {
            warnings.push(format!(
                "transition '{}' is not an xfade transition, using fade",
                args.transition
            ));
            "fade".to_string()
        };
        let preset = if PRESETS.contains(&args.preset.as_str()) {
            args.preset.clone()
        } else {
            warnings.push(format!(
                "preset '{}' is not a libx264 preset, using medium",
                args.preset
            ));
            "medium".to_string()
        };
        Self {
            fps,
            crf,
            preset,
            fade,
            transition,
            scale,
            preview: args.preview,
            warnings,
        }
    }

    /// 写进报告的一行字：出问题时要能一眼看出这条片子是用什么参数渲的。
    pub fn describe(&self) -> String {
        let mut text = format!(
            "h264 · crf={} · {} · {}fps · yuv420p · bt709 · {}+{:.2}s",
            self.crf, self.preset, self.fps, self.transition, self.fade
        );
        if self.scale > 1 {
            text.push_str(&format!(
                " · {}× supersample → lanczos {WIDTH}×{HEIGHT}",
                self.scale
            ));
        }
        if self.preview {
            text.push_str(" · preview");
        }
        text
    }
}

fn clamp_int(value: u32, (low, high): (u32, u32), name: &str, warnings: &mut Vec<String>) -> u32 {
    if value < low || value > high {
        let clamped = value.clamp(low, high);
        warnings.push(format!(
            "{name}={value} is outside {low}–{high}, clamped to {clamped}"
        ));
        return clamped;
    }
    value
}

fn clamp_float(value: f64, (low, high): (f64, f64), name: &str, warnings: &mut Vec<String>) -> f64 {
    if !value.is_finite() {
        warnings.push(format!("{name} is not a number, using {low}"));
        return low;
    }
    if value < low || value > high {
        let clamped = value.clamp(low, high);
        warnings.push(format!(
            "{name}={value} is outside {low}–{high}, clamped to {clamped}"
        ));
        return clamped;
    }
    value
}
