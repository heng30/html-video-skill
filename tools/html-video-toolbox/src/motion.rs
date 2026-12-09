use crate::screenshot::{TempProfile, chrome_config, find_chrome};
use crate::text::{print_json, read_json};
use anyhow::{Context, Result, anyhow, bail};
use chromiumoxide::{
    Page,
    browser::Browser,
    cdp::browser_protocol::{
        emulation::SetDeviceMetricsOverrideParams,
        page::{CaptureScreenshotFormat, CaptureScreenshotParams, Viewport},
    },
};
use futures::StreamExt;
use serde_json::Value;
use std::path::{Path, PathBuf};

const WIDTH: i64 = 1920;
const HEIGHT: i64 = 1080;
/// 与 compose 一致：画面在首句开口前 200ms 切入。
const SHOT_LEAD_MS: i64 = 200;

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
            let start: usize = start.trim().parse().context(format!("invalid range: {part}"))?;
            let end: usize = end.trim().parse().context(format!("invalid range: {part}"))?;
            indexes.extend((start..=end).filter(|i| *i >= 1 && *i <= total).map(|i| i - 1));
        } else {
            let index: usize = part.parse().context(format!("invalid shot number: {part}"))?;
            if index >= 1 && index <= total {
                indexes.push(index - 1);
            }
        }
    }
    indexes.sort_unstable();
    indexes.dedup();
    Ok(indexes)
}

/// 镜头区间表：`shots.json` 优先，没有就退回 `slides/pages.json`（两者同构）。
fn read_ranges(root: &Path) -> Result<Vec<Value>> {
    let shots = root.join("shots.json");
    let path = if shots.exists() {
        shots
    } else {
        root.join("slides/pages.json")
    };
    let data = read_json(&path).with_context(|| {
        format!(
            "cannot read {} (write shots.json: {{\"shots\":[{{\"from\":1,\"to\":2}},...]}})",
            path.display()
        )
    })?;
    Ok(data["shots"]
        .as_array()
        .or_else(|| data["pages"].as_array())
        .cloned()
        .unwrap_or_default())
}

fn ffmpeg(args: &[String], what: &str) -> Result<()> {
    let output = std::process::Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-nostdin"])
        .args(args)
        .output()
        .with_context(|| format!("failed to run ffmpeg for {what}"))?;
    if !output.status.success() {
        bail!(
            "ffmpeg failed for {what}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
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
) -> Result<Vec<u8>> {
    page.evaluate_expression(seek_js(index, seconds, duration, cues))
        .await
        .with_context(|| format!("seek failed at shot {} t={seconds:.3}", index + 1))?;
    let params = CaptureScreenshotParams::builder()
        .format(CaptureScreenshotFormat::Jpeg)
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

async fn render_shot(
    page: &Page,
    frames_dir: &Path,
    index: usize,
    first_frame: i64,
    last_frame: i64,
    fps: u32,
    duration: f64,
    cues: &[f64],
) -> Result<usize> {
    let mut count = 0usize;
    for global in first_frame..last_frame {
        let seconds = (global - first_frame) as f64 / fps as f64;
        let bytes = capture_frame(page, index, seconds, duration, cues).await?;
        let path = frames_dir.join(format!("{:05}.jpg", count + 1));
        std::fs::write(&path, &bytes)
            .with_context(|| format!("cannot write {}", path.display()))?;
        count += 1;
    }
    Ok(count)
}

async fn run_async(args: Args) -> Result<()> {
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

    let fps = args.fps as i64;
    let frame_at = |ms: i64| (ms * fps + 500) / 1000;
    let segments_dir = root.join(".motion");
    std::fs::create_dir_all(&segments_dir)?;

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
    page.execute(SetDeviceMetricsOverrideParams::new(
        WIDTH, HEIGHT, 1.0, false,
    ))
    .await?;
    page.goto(format!("file://{}", html.display())).await?;
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;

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

    let mut rendered = 0usize;
    // 交叉溶溶解要额外多渲染一段尾巴作为下一镜头的叠化源。
    let fade_frames = (args.fade * args.fps as f64).round().max(0.0) as i64;
    for index in pending {
        let segment = &segments[index];
        let first = frame_at(segment.start_ms);
        let own_last = frame_at(segment.end_ms);
        // 每段（含最后一段）都多渲一个 fade 尾巴：xfade 的 offset 按
        // “前面所有镜头原时长之和减去一个 fade”递推，少一个尾巴就整体短 fade 秒。
        let tail = if args.fade > 0.0 { fade_frames } else { 0 };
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
            (own_last - first) as f64 / args.fps as f64
        );
        let duration = (own_last - first) as f64 / args.fps as f64;
        // 镜头内每句开口的相对秒数：模板用 data-cue="N" 按句子序号定位元素，
        // 手写秒数不再参与，配音与动效天然对齐。
        let from = ranges[index]["from"].as_i64().unwrap_or(1) as usize;
        let to = ranges[index]["to"].as_i64().unwrap_or(1) as usize;
        let cues: Vec<f64> = (from..=to)
            .map(|n| {
                let start = sentences[n - 1]["start_ms"].as_i64().unwrap_or(0);
                (start - segment.start_ms) as f64 / 1000.0
            })
            .collect();
        render_shot(
            &page,
            &frames_dir,
            index,
            first,
            last,
            args.fps,
            duration,
            &cues,
        )
        .await?;

        let segment_path = segments_dir.join(format!("shot-{:02}.mp4", index + 1));
        ffmpeg(
            &[
                "-framerate".into(),
                args.fps.to_string(),
                "-i".into(),
                frames_dir.join("%05d.jpg").display().to_string(),
                "-c:v".into(),
                "libx264".into(),
                "-preset".into(),
                args.preset.clone(),
                "-crf".into(),
                args.crf.to_string(),
                "-vf".into(),
                "scale=in_range=full:out_range=tv,format=yuv420p".into(),
                "-color_range".into(),
                "tv".into(),
                "-colorspace".into(),
                "bt709".into(),
                "-pix_fmt".into(),
                "yuv420p".into(),
                "-r".into(),
                args.fps.to_string(),
                segment_path.display().to_string(),
            ],
            &format!("shot {}", index + 1),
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
    let audio = root.join("voice/full.wav");
    let fps = args.fps as f64;
    if args.fade > 0.0 && segments.len() > 1 {
        // 交叉溶解：每段多渲染了 fade 秒尾巴，xfade 在尾巴上叠化，
        // 总长仍是各镜头原时长之和，音画不漂。
        let mut command = vec!["-i".to_string()];
        let mut filter = String::new();
        let mut offset = 0.0f64;
        let mut label = String::new();
        for index in 0..segments.len() {
            let path = segments_dir.join(format!("shot-{:02}.mp4", index + 1));
            let own = (frame_at(segments[index].end_ms) - frame_at(segments[index].start_ms)) as f64 / fps;
            if index > 0 {
                command.push("-i".to_string());
            }
            command.push(path.display().to_string());
            if index == 0 {
                label = "[0:v]".to_string();
                offset = own;
                continue;
            }
            let next = if index + 1 == segments.len() {
                "[vout]".to_string()
            } else {
                format!("[v{index}]")
            };
            filter.push_str(&format!(
                "{label}[{index}:v]xfade=transition=fade:duration={:.3}:offset={:.3}{next};",
                args.fade,
                (offset - args.fade).max(0.0)
            ));
            label = next;
            offset += own;
        }
        filter.truncate(filter.len() - 1);
        let audio_index = segments.len();
        command.push("-i".to_string());
        command.push(audio.display().to_string());
        command.extend([
            "-filter_complex".into(),
            filter,
            "-map".into(),
            "[vout]".into(),
            "-map".into(),
            format!("{audio_index}:a"),
            "-c:v".into(),
            "libx264".into(),
            "-preset".into(),
            args.preset.clone(),
            "-crf".into(),
            args.crf.to_string(),
            "-color_range".into(),
            "tv".into(),
            "-colorspace".into(),
            "bt709".into(),
            "-pix_fmt".into(),
            "yuv420p".into(),
            "-r".into(),
            args.fps.to_string(),
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            "192k".into(),
            "-movflags".into(),
            "+faststart".into(),
            "-shortest".into(),
            out.display().to_string(),
        ]);
        ffmpeg(&command, "concat with crossfade")?;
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
        ffmpeg(
            &[
                "-f".into(),
                "concat".into(),
                "-safe".into(),
                "0".into(),
                "-i".into(),
                list_path.display().to_string(),
                "-i".into(),
                audio.display().to_string(),
                "-map".into(),
                "0:v".into(),
                "-map".into(),
                "1:a".into(),
                "-c:v".into(),
                "copy".into(),
                "-c:a".into(),
                "aac".into(),
                "-b:a".into(),
                "192k".into(),
                "-movflags".into(),
                "+faststart".into(),
                out.display().to_string(),
            ],
            "concat",
        )?;
    }

    print_json(&serde_json::json!({
        "ok": true,
        "mp4": out.display().to_string(),
        "shots": segments.len(),
        "rendered": rendered,
        "fps": args.fps,
        "subtitles_embedded": false,
    }));
    Ok(())
}

pub fn run(args: Args) -> Result<()> {
    let runtime = tokio::runtime::Runtime::new().context("failed to create tokio runtime")?;
    runtime.block_on(run_async(args))
}
