//! 动效版渲染：`motion.html` + `shots.json` + `voice/timeline.json` → `final-dyn.mp4`。
//!
//! 一条 `seek(t) → 截图 → ffmpeg 编码单镜头 mp4 → xfade 拼接` 的流水线。三件事分出去：
//! `settings` 管参数校验，`ffmpeg` 管调用与超时，`qa` 管渲完自查。这里只留编排。
//!
//! `--preview` 只渲每镜头两张静帧就退出：几十秒内就能看出排版有没有崩，
//! 不用等十几分钟的成片；两张静帧完全一样即为动效没动的镜头。

mod ffmpeg;
mod qa;
mod settings;

use crate::text::{print_json, read_json};
use anyhow::{Context, Result, anyhow, bail};
use chromiumoxide::{
    Page,
    browser::{Browser, BrowserConfig},
    cdp::browser_protocol::{
        emulation::SetDeviceMetricsOverrideParams,
        page::{CaptureScreenshotFormat, CaptureScreenshotParams, Viewport},
    },
};
use futures::StreamExt;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

use ffmpeg::Runner;
use settings::Settings;

const WIDTH: i64 = 1920;
const HEIGHT: i64 = 1080;
/// 画面在首句开口前 200ms 切入。
const SHOT_LEAD_MS: i64 = 200;
/// 单镜头编码与整片拼接的超时基准（秒），按帧数再放大。
const SHOT_TIMEOUT: u64 = 600;
const CONCAT_TIMEOUT: u64 = 900;
/// 预览取每镜头这两个进度点出图；两点画面一致说明这个镜头没有运动。
const PREVIEW_FRACTIONS: [f64; 2] = [0.25, 0.7];

struct TempProfile(PathBuf);

impl TempProfile {
    fn new() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        Self(std::env::temp_dir().join(format!(
            "html-video-motion-{}-{nanos}",
            std::process::id()
        )))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempProfile {
    fn drop(&mut self) {
        // Chromium 退出时会重建 profile 目录，删到它不再出现为止。
        for _ in 0..40 {
            if !self.0.exists() {
                return;
            }
            let _ = std::fs::remove_dir_all(&self.0);
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn find_chrome(cli: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(path) = cli {
        if !path.is_file() {
            bail!("Chromium not found: {}", path.display());
        }
        return Ok(path);
    }
    let candidates = [
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
        "/usr/bin/google-chrome",
        "/usr/bin/google-chrome-stable",
        "/usr/bin/brave",
        "/usr/bin/brave-browser",
        "/opt/brave.com/brave/brave-browser",
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    ];
    if let Some(path) = candidates.iter().map(PathBuf::from).find(|p| p.is_file()) {
        return Ok(path);
    }
    for dir in ["/nix/store", "/snap/bin"] {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.contains("chrom") {
                let path = if dir == "/snap/bin" {
                    entry.path()
                } else {
                    entry.path().join("chrome-linux/chrome")
                };
                if path.is_file() {
                    return Ok(path);
                }
            }
        }
    }
    bail!("no Chromium/Chrome found, set --chrome-path or CHROME_PATH")
}

fn chrome_config(chrome: PathBuf, profile: &Path) -> Result<BrowserConfig> {
    BrowserConfig::builder()
        .chrome_executable(chrome)
        .user_data_dir(profile)
        .arg("--no-sandbox")
        .arg("--disable-gpu")
        .arg("--disable-dev-shm-usage")
        .arg("--hide-scrollbars")
        .window_size(1920, 3840)
        .build()
        .map_err(|e| anyhow!("invalid Chromium config: {e}"))
}

/// 进入某个镜头的转场：`shots.json` 里可逐镜头覆盖，没写就落到命令行那份。
struct Step {
    name: String,
    fade: f64,
}

#[derive(clap::Args)]
pub struct Args {
    /// article directory
    pub dir: PathBuf,
    /// output video (relative to the article directory)
    #[arg(long, default_value = "final-dyn.mp4")]
    pub out: PathBuf,
    #[arg(long, default_value_t = 25)]
    pub fps: u32,
    #[arg(long, default_value_t = 20)]
    pub crf: u32,
    #[arg(long, default_value = "medium")]
    pub preset: String,
    /// shot range to render, e.g. "1-3", "2,5", 1-based; other shots are reused from disk
    #[arg(long, default_value = "")]
    pub only: String,
    /// re-render shots even when their segment already exists
    #[arg(long)]
    pub force: bool,
    /// keep the extracted frame sequence
    #[arg(long)]
    pub keep_frames: bool,
    /// crossfade between shots in seconds (0 disables it and stream-copies instead)
    #[arg(long, default_value_t = 0.4)]
    pub fade: f64,
    /// render a silent film: no voice track is muxed at all
    #[arg(long)]
    pub mute: bool,
    /// transition between shots, any ffmpeg xfade name (fade, wipeleft, smoothleft, circleopen…)
    #[arg(long, default_value = "fade")]
    pub transition: String,
    /// render two stills per shot into .motion/qa and stop, no encoding
    #[arg(long)]
    pub preview: bool,
    /// supersample factor: render at N× and downscale with lanczos (1 disables it)
    #[arg(long, default_value_t = 1)]
    pub scale: u32,
    /// Chromium/Chrome executable
    #[arg(long, env = "CHROME_PATH")]
    pub chrome_path: Option<PathBuf>,
}

fn parse_range(range: &str, total: usize) -> Result<Vec<usize>> {
    if range.trim().is_empty() {
        return Ok((0..total).collect());
    }
    let mut indexes = Vec::new();
    for part in range.split(',') {
        let part = part.trim();
        if let Some((start, end)) = part.split_once('-') {
            let start: usize = start
                .trim()
                .parse()
                .context(format!("invalid range: {part}"))?;
            let end: usize = end
                .trim()
                .parse()
                .context(format!("invalid range: {part}"))?;
            indexes.extend(
                (start..=end)
                    .filter(|i| *i >= 1 && *i <= total)
                    .map(|i| i - 1),
            );
        } else {
            let index: usize = part
                .parse()
                .context(format!("invalid shot number: {part}"))?;
            if index >= 1 && index <= total {
                indexes.push(index - 1);
            }
        }
    }
    indexes.sort_unstable();
    indexes.dedup();
    Ok(indexes)
}

fn read_ranges(root: &Path) -> Result<Vec<Value>> {
    let path = root.join("shots.json");
    let data = read_json(&path).with_context(|| {
        format!(
            "cannot read {} (write shots.json: {{\"shots\":[{{\"from\":1,\"to\":2}},...]}})",
            path.display()
        )
    })?;
    Ok(data["shots"].as_array().cloned().unwrap_or_default())
}

/// seek 后连等两帧再截，避免截到 settle 之前的画面。
/// `cues` 是本镜头内每句开口的相对秒数，页面用 `data-cue` 按句子序号取。
fn seek_js(index: usize, seconds: f64, duration: f64, cues: &[f64]) -> String {
    let cues: Vec<String> = cues.iter().map(|c| format!("{c:.3}")).collect();
    format!(
        "(async () => {{\n  window.__hv.select({index}, {duration:.6}, [{}]);\n  window.__hv.seek({seconds:.6});\n  \
         await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));\n  \
         return window.__hv.seeked({seconds:.6});\n}})()",
        cues.join(",")
    )
}

async fn capture_frame(
    page: &Page,
    index: usize,
    seconds: f64,
    duration: f64,
    cues: &[f64],
    png: bool,
) -> Result<Vec<u8>> {
    page.evaluate_expression(seek_js(index, seconds, duration, cues))
        .await
        .with_context(|| format!("seek failed at shot {} t={seconds:.3}", index + 1))?;
    // 预览帧要肉眼查排版，用 PNG；成片帧走 JPEG 92，两倍超采样下缩回来看不出差。
    let params = CaptureScreenshotParams::builder()
        .format(if png {
            CaptureScreenshotFormat::Png
        } else {
            CaptureScreenshotFormat::Jpeg
        })
        .quality(92)
        .clip(
            Viewport::builder()
                .x(0.0)
                .y(0.0)
                .width(WIDTH as f64)
                .height(HEIGHT as f64)
                .scale(1.0)
                .build()
                .map_err(|e| anyhow!("invalid viewport: {e}"))?,
        )
        .build();
    let result = page.execute(params).await?;
    let data: &str = result.result.data.as_ref();
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(data)
        .context("failed to decode screenshot data")
}

#[allow(clippy::too_many_arguments)]
async fn render_shot(
    page: &Page,
    frames_dir: &Path,
    index: usize,
    shots: usize,
    first_frame: i64,
    last_frame: i64,
    settings: &Settings,
    duration: f64,
    cues: &[f64],
    cancelled: &AtomicBool,
) -> Result<usize> {
    let total = (last_frame - first_frame) as usize;
    let step = (total / 10).max(1);
    let started = Instant::now();
    let mut count = 0usize;
    for global in first_frame..last_frame {
        if cancelled.load(Ordering::Relaxed) {
            bail!(
                "cancelled at shot {} ({count}/{total} frames); finished shots are kept",
                index + 1
            );
        }
        let seconds = (global - first_frame) as f64 / settings.fps as f64;
        let bytes = capture_frame(page, index, seconds, duration, cues, false).await?;
        let path = frames_dir.join(format!("{:05}.jpg", count + 1));
        std::fs::write(&path, &bytes)
            .with_context(|| format!("cannot write {}", path.display()))?;
        count += 1;
        if count % step == 0 || count == total {
            let per_frame = started.elapsed().as_secs_f64() / count as f64;
            eprintln!(
                "shot {}/{shots}: {count}/{total} frames · {:.0} ms/frame · eta {:.0}s",
                index + 1,
                per_frame * 1000.0,
                per_frame * (total - count) as f64
            );
        }
    }
    Ok(count)
}

/// 本镜头内每句开口的相对秒数：模板用 `data-cue="N"` 按句子序号定位元素，
/// 手写秒数不参与，配音与动效天然对齐。
fn cues_for(segment: &crate::timeline::Segment, range: &Value, sentences: &[Value]) -> Vec<f64> {
    let from = range["from"].as_i64().unwrap_or(1) as usize;
    let to = range["to"].as_i64().unwrap_or(1) as usize;
    (from..=to)
        .map(|n| {
            let start = sentences[n - 1]["start_ms"].as_i64().unwrap_or(0);
            (start - segment.start_ms) as f64 / 1000.0
        })
        .collect()
}

/// 渲前静帧：每镜头按 `PREVIEW_FRACTIONS` 出两张 PNG 落 `.motion/qa/`，顺带查
/// 「两张一样」= 这个镜头的动效根本没动。不编码、不碰 `.motion/shot-NN.mp4`。
async fn preview(
    page: &Page,
    root: &Path,
    segments: &[crate::timeline::Segment],
    selected: &[usize],
    ranges: &[Value],
    sentences: &[Value],
) -> Result<()> {
    let dir = root.join(".motion/qa");
    std::fs::create_dir_all(&dir)?;
    let mut stills = Vec::new();
    let mut warnings = Vec::new();
    for index in selected {
        let segment = &segments[*index];
        let index = *index;
        let duration = (segment.end_ms - segment.start_ms) as f64 / 1000.0;
        if duration <= 0.0 {
            bail!("shot {} has no duration", index + 1);
        }
        let cues = cues_for(segment, &ranges[index], sentences);
        let mut paths = Vec::new();
        for fraction in PREVIEW_FRACTIONS {
            let seconds = duration * fraction;
            let bytes = capture_frame(page, index, seconds, duration, &cues, true).await?;
            let path = dir.join(format!(
                "shot-{:02}-{:02}.png",
                index + 1,
                (fraction * 100.0) as u32
            ));
            std::fs::write(&path, &bytes)
                .with_context(|| format!("cannot write {}", path.display()))?;
            stills.push(json!({
                "shot": index + 1,
                "fraction": fraction,
                "seconds": (seconds * 100.0).round() / 100.0,
                "file": path.display().to_string(),
                "bytes": bytes.len(),
            }));
            paths.push(path);
        }
        if std::fs::read(&paths[0])? == std::fs::read(&paths[1])? {
            warnings.push(format!(
                "shot {}: the two stills are identical, nothing moves between them",
                index + 1
            ));
        }
    }
    for warning in &warnings {
        eprintln!("warning: {warning}");
    }
    print_json(&json!({
        "ok": warnings.is_empty(),
        "preview": true,
        "shots": segments.len(),
        "rendered": selected.len(),
        "dir": dir.display().to_string(),
        "stills": stills,
        "warnings": warnings,
    }));
    Ok(())
}

/// 一次过搞定三件事：截图是 full range 转 tv、超采样时 lanczos 缩回成片尺寸、
/// 把 bt709 三标签写进帧元数据。标签只能走 setparams——这个 ffmpeg 构建里
/// `-color_primaries` / `-color_trc` 当输出参数不生效，只剩一个 colorspace。
fn scale_filter() -> String {
    format!(
        "scale={WIDTH}:{HEIGHT}:flags=lanczos+accurate_rnd+full_chroma_int:in_range=full:out_range=tv,\
         setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709,format=yuv420p"
    )
}

/// 编码器参数：单镜头与整片拼接必须用同一套，否则拼接处会有一帧的色差。
fn encoder_args(settings: &Settings) -> Vec<String> {
    vec![
        "-c:v".into(),
        "libx264".into(),
        "-preset".into(),
        settings.preset.clone(),
        "-crf".into(),
        settings.crf.to_string(),
        "-pix_fmt".into(),
        "yuv420p".into(),
        "-r".into(),
        settings.fps.to_string(),
        "-colorspace".into(),
        "bt709".into(),
    ]
}

async fn run_async(args: Args) -> Result<()> {
    let settings = Settings::resolve(&args);
    for warning in &settings.warnings {
        eprintln!("warning: {warning}");
    }
    // Ctrl-C 不直接杀进程：置位后由渲染循环收尾，已渲好的镜头下次直接复用。
    let cancelled = Arc::new(AtomicBool::new(false));
    {
        let flag = Arc::clone(&cancelled);
        tokio::spawn(async move {
            while tokio::signal::ctrl_c().await.is_ok() {
                flag.store(true, Ordering::Relaxed);
            }
        });
    }
    let root = args
        .dir
        .canonicalize()
        .map_err(|_| anyhow!("directory not found: {}", args.dir.display()))?;
    let html = root.join("motion.html");
    if !html.is_file() {
        bail!("missing {}", html.display());
    }
    let ranges = read_ranges(&root)?;
    let (sentences, total_ms) = crate::timeline::read_timeline(&root)?;
    let segments = crate::timeline::segments(&ranges, &sentences, total_ms, SHOT_LEAD_MS)?;

    // 逐镜头转场：第 i 项是「切进第 i 个镜头」用的转场，第 0 项不会用到。
    let plan: Vec<Step> = ranges
        .iter()
        .enumerate()
        .map(|(index, range)| {
            let name = range["transition"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| settings.transition.clone());
            let name = if settings::is_transition(&name) {
                name
            } else {
                eprintln!(
                    "warning: shot {}: '{}' is not an xfade transition, using {}",
                    index + 1,
                    name,
                    settings.transition
                );
                settings.transition.clone()
            };
            let fade = range["fade"]
                .as_f64()
                .unwrap_or(settings.fade)
                .clamp(0.0, 2.0);
            Step { name, fade }
        })
        .collect();
    // 混用时把 0 秒的转场抬到一帧：xfade 不接受 0 时长。
    let plan: Vec<Step> = plan
        .into_iter()
        .map(|step| Step {
            name: step.name,
            fade: if step.fade > 0.0 {
                step.fade
            } else {
                1.0 / settings.fps as f64
            },
        })
        .collect();

    let fps = settings.fps as i64;
    let frame_at = |ms: i64| (ms * fps + 500) / 1000;
    let segments_dir = root.join(".motion");
    std::fs::create_dir_all(&segments_dir)?;
    let runner = Runner::new(segments_dir.join("ffmpeg.log"))?;

    let selected = parse_range(&args.only, segments.len())?;
    if selected.is_empty() {
        bail!("no shots in the selected range");
    }
    let pending: Vec<usize> = selected
        .iter()
        .copied()
        .filter(|i| args.force || !segments_dir.join(format!("shot-{:02}.mp4", i + 1)).exists())
        .collect();

    let chrome = find_chrome(args.chrome_path.clone())?;
    let profile = TempProfile::new();
    let config = chrome_config(chrome, profile.path())?;
    let (mut browser, mut handler) = Browser::launch(config)
        .await
        .context("failed to launch Chromium (set --chrome-path)")?;
    let handler_task = tokio::spawn(async move { while handler.next().await.is_some() {} });

    let page: Page = browser.new_page("about:blank").await?;
    // 超采样走 deviceScaleFactor：CSS 布局仍是 1920×1080，像素翻倍，
    // 不会像改视口尺寸那样把 vh/vw 与字号一起带偏。
    page.execute(SetDeviceMetricsOverrideParams::new(
        WIDTH,
        HEIGHT,
        settings.scale as f64,
        false,
    ))
    .await?;
    page.goto(format!("file://{}", html.display())).await?;
    tokio::time::sleep(Duration::from_secs(2)).await;

    let shots_js: String = page
        .evaluate_expression("String(window.__hv ? window.__hv.count() : -1)")
        .await?
        .into_value()
        .context("page does not expose window.__hv (motion.html must define select/seek/count)")?;
    let shots: usize = shots_js.trim().parse().context("failed to count shots")?;
    if shots != segments.len() {
        bail!(
            "motion.html has {shots} .shot but the timeline defines {} shots",
            segments.len()
        );
    }

    if settings.preview {
        let result = preview(&page, &root, &segments, &selected, &ranges, &sentences).await;
        let _ = browser.close().await;
        let _ = handler_task.await;
        return result;
    }

    let mut rendered = 0usize;
    for index in pending {
        let segment = &segments[index];
        let first = frame_at(segment.start_ms);
        let own_last = frame_at(segment.end_ms);
        // 尾巴是「切出本镜头」那个转场的 fade：xfade 在下一段起点开始叠化，
        // 前一段必须多出这一段素材供它溶解；最后一段之后没有转场，不留尾巴。
        let tail = match plan.get(index + 1) {
            Some(next) => (next.fade * settings.fps as f64).round().max(0.0) as i64,
            None => 0,
        };
        let last = own_last + tail;
        if last <= first {
            bail!("shot {} has no frames", index + 1);
        }
        let frames_dir = segments_dir.join(format!("frames-{:02}", index + 1));
        let _ = std::fs::remove_dir_all(&frames_dir);
        std::fs::create_dir_all(&frames_dir)?;
        let total = last - first;
        eprintln!(
            "shot {}/{}: {} frames ({:.2}s)",
            index + 1,
            segments.len(),
            total,
            (own_last - first) as f64 / settings.fps as f64
        );
        let duration = (own_last - first) as f64 / settings.fps as f64;
        let cues = cues_for(segment, &ranges[index], &sentences);
        render_shot(
            &page,
            &frames_dir,
            index,
            segments.len(),
            first,
            last,
            &settings,
            duration,
            &cues,
            &cancelled,
        )
        .await?;

        let segment_path = segments_dir.join(format!("shot-{:02}.mp4", index + 1));
        let mut encode = vec![
            "-framerate".to_string(),
            settings.fps.to_string(),
            "-i".to_string(),
            frames_dir.join("%05d.jpg").display().to_string(),
            "-vf".to_string(),
            scale_filter(),
        ];
        encode.extend(encoder_args(&settings));
        encode.push(segment_path.display().to_string());
        runner.run(
            &encode,
            &format!("shot {}", index + 1),
            ffmpeg::timeout_for(total, SHOT_TIMEOUT),
        )?;
        if !args.keep_frames {
            let _ = std::fs::remove_dir_all(&frames_dir);
        }
        rendered += 1;
    }

    browser.close().await?;
    let _ = handler_task.await;

    let mut missing = Vec::new();
    for index in 0..segments.len() {
        let path = segments_dir.join(format!("shot-{:02}.mp4", index + 1));
        if !path.exists() {
            missing.push(index + 1);
        }
    }
    if !missing.is_empty() {
        bail!(
            "shots not rendered yet: {:?} (run without --only, or add them to --only)",
            missing
        );
    }

    let out = root.join(&args.out);
    // --mute 干脆不挂音轨：没有声的片子不该塞一条静音 aac 进去。
    let audio = if args.mute {
        None
    } else {
        Some(root.join("voice/full.wav"))
    };
    // 整片帧数：各镜头原时长之和，用来放大拼接的超时预算。
    let total_frames: i64 = segments
        .iter()
        .map(|segment| frame_at(segment.end_ms) - frame_at(segment.start_ms))
        .sum();
    if segments.len() > 1 {
        // 交叉溶解：每段多渲染了 fade 秒尾巴，xfade 在尾巴上叠化，
        // 总长仍是各镜头原时长之和，音画不漂。
        let mut command = vec!["-i".to_string()];
        let mut filter = String::new();
        // fadeblack 的黑场是转场本身，渲后自查要放它一马。
        let mut intentional_black: Vec<(f64, f64)> = Vec::new();
        // elapsed 是已经拼好的时长；切进第 i 段的 offset = elapsed - fade_i。
        let mut elapsed = 0.0f64;
        let mut label = String::new();
        for index in 0..segments.len() {
            let path = segments_dir.join(format!("shot-{:02}.mp4", index + 1));
            let own = (frame_at(segments[index].end_ms) - frame_at(segments[index].start_ms))
                as f64
                / fps as f64;
            if index > 0 {
                command.push("-i".to_string());
            }
            command.push(path.display().to_string());
            if index == 0 {
                label = "[0:v]".to_string();
                elapsed = own;
                continue;
            }
            let next = if index + 1 == segments.len() {
                "[vout]".to_string()
            } else {
                format!("[v{index}]")
            };
            let step = &plan[index];
            // 叠化区间是 [elapsed, elapsed + fade]：第二段第 0 帧正好落在自己的镜头起点，
            // 画面才和字幕的句子时间对齐（offset 提前一个 fade 会让每个镜头早 0.4 秒）。
            let offset = elapsed;
            if step.name.contains("black") {
                let mid = offset + step.fade / 2.0;
                intentional_black.push((mid - step.fade, mid + step.fade));
            }
            filter.push_str(&format!(
                "{label}[{index}:v]xfade=transition={}:duration={:.3}:offset={:.3}{next};",
                step.name, step.fade, offset
            ));
            label = next;
            elapsed += own;
        }
        filter.truncate(filter.len() - 1);
        let audio_index = segments.len();
        // 输入必须全部排在输出选项之前，音频也得在 -filter_complex 之前挂上。
        if let Some(audio) = &audio {
            command.push("-i".to_string());
            command.push(audio.display().to_string());
        }
        command.extend(["-filter_complex".into(), filter]);
        command.extend(["-map".into(), "[vout]".into()]);
        command.extend(encoder_args(&settings));
        if audio.is_some() {
            command.extend(["-map".into(), format!("{audio_index}:a")]);
            command.extend([
                "-c:a".into(),
                "aac".into(),
                "-b:a".into(),
                "192k".into(),
                "-shortest".into(),
            ]);
        }
        command.extend([
            "-movflags".into(),
            "+faststart".into(),
            out.display().to_string(),
        ]);
        runner.run(
            &command,
            "concat with crossfade",
            ffmpeg::timeout_for(total_frames, CONCAT_TIMEOUT),
        )?;
        let report = qa::inspect(&out, audio.as_deref(), &intentional_black)?;
        for warning in report["warnings"].as_array().into_iter().flatten() {
            eprintln!("warning: {}", warning.as_str().unwrap_or_default());
        }
        print_json(&json!({
            "ok": true,
            "mp4": out.display().to_string(),
            "shots": segments.len(),
            "rendered": rendered,
            "render": settings.describe(),
            "qa": report,
            "audio": audio.is_some(),
            "subtitles_embedded": false,
        }));
        return Ok(());
    } else {
        let list_path = segments_dir.join("concat.txt");
        let mut lines = String::new();
        for index in 0..segments.len() {
            let path = segments_dir.join(format!("shot-{:02}.mp4", index + 1));
            lines.push_str(&format!(
                "file '{}'\n",
                path.display().to_string().replace('\'', "'\\''")
            ));
        }
        std::fs::write(&list_path, lines)?;
        let mut command: Vec<String> = [
            "-f",
            "concat",
            "-safe",
            "0",
            "-i",
            &list_path.display().to_string(),
        ]
        .into_iter()
        .map(String::from)
        .collect();
        if let Some(audio) = &audio {
            command.extend(["-i".into(), audio.display().to_string()]);
        }
        command.extend(["-map".into(), "0:v".into(), "-c:v".into(), "copy".into()]);
        if audio.is_some() {
            command.extend([
                "-map".into(),
                "1:a".into(),
                "-c:a".into(),
                "aac".into(),
                "-b:a".into(),
                "192k".into(),
            ]);
        }
        command.extend([
            "-movflags".into(),
            "+faststart".into(),
            out.display().to_string(),
        ]);
        runner.run(
            &command,
            "concat",
            ffmpeg::timeout_for(total_frames, CONCAT_TIMEOUT),
        )?;
    }

    let report = qa::inspect(&out, audio.as_deref(), &[])?;
    for warning in report["warnings"].as_array().into_iter().flatten() {
        eprintln!("warning: {}", warning.as_str().unwrap_or_default());
    }
    print_json(&json!({
        "ok": true,
        "mp4": out.display().to_string(),
        "shots": segments.len(),
        "rendered": rendered,
        "render": settings.describe(),
        "qa": report,
        "audio": audio.is_some(),
        "subtitles_embedded": false,
    }));
    Ok(())
}

pub fn run(args: Args) -> Result<()> {
    let runtime = tokio::runtime::Runtime::new().context("failed to create tokio runtime")?;
    runtime.block_on(run_async(args))
}
