//! ffmpeg 调用：stderr 落盘而不是走管道。
//!
//! 管道在受限环境里会直接 EPERM，长日志还会顶满缓冲区；落盘没有这两个问题，
//! 而且渲完还能翻 `.motion/ffmpeg.log` 看它到底在抱怨什么。超时是最后一道保险：
//! ffmpeg 卡在等 stdin 或某个坏帧上时，整条流水线不该陪着一起挂。

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(100);

pub struct Runner {
    log: PathBuf,
}

impl Runner {
    pub fn new(log: PathBuf) -> Result<Self> {
        if let Some(parent) = log.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&log, b"").with_context(|| format!("cannot write {}", log.display()))?;
        Ok(Self { log })
    }

    /// 跑一条 ffmpeg；失败时把日志尾巴带进错误里，`what` 说明是哪一步。
    pub fn run(&self, args: &[String], what: &str, timeout: Duration) -> Result<()> {
        let stderr = std::fs::OpenOptions::new()
            .append(true)
            .open(&self.log)
            .with_context(|| format!("cannot append to {}", self.log.display()))?;
        let mut child = Command::new("ffmpeg")
            .args(["-hide_banner", "-v", "error", "-y", "-nostdin"])
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(stderr.try_clone()?)
            .spawn()
            .with_context(|| format!("failed to run ffmpeg for {what}"))?;
        let started = Instant::now();
        loop {
            match child.try_wait()? {
                Some(status) if status.success() => return Ok(()),
                Some(status) => bail!("ffmpeg failed for {what} ({status}): {}", self.tail()),
                None if started.elapsed() > timeout => {
                    let _ = child.kill();
                    let _ = child.wait();
                    bail!(
                        "ffmpeg timed out after {}s for {what}: {}",
                        timeout.as_secs(),
                        self.tail()
                    );
                }
                None => std::thread::sleep(POLL),
            }
        }
    }

    /// 日志的最后两行非空内容：够指明原因，又不至于把 stderr 全糊到报错里。
    fn tail(&self) -> String {
        let mut text = String::new();
        if let Ok(mut file) = std::fs::File::open(&self.log) {
            let _ = file.read_to_string(&mut text);
        }
        let lines: Vec<&str> = text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .collect();
        lines[lines.len().saturating_sub(2)..].join(" | ")
    }
}

/// 超时按帧数放大：300 帧是基准预算，短镜头不该等，长镜头也不该被卡死。
pub fn timeout_for(frames: i64, base: u64) -> Duration {
    let scale = (frames as f64 / 300.0).clamp(0.25, 4.0);
    Duration::from_secs((base as f64 * scale) as u64)
}

/// 探一条媒体的时长（秒），读不到返回 None。
pub fn probe_seconds(path: &Path) -> Option<f64> {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=nw=1:nk=1",
        ])
        .arg(path)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout).trim().parse().ok()
}

/// 读成片的色彩标签。ffprobe 会给每个字段一行 `key=value`，缺的字段直接不出现。
pub fn probe_colors(path: &Path) -> Value {
    let output = match Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=color_range,color_space,color_primaries,color_transfer",
            "-of",
            "default=nw=1",
        ])
        .arg(path)
        .output()
    {
        Ok(output) => output,
        Err(_) => return json!({}),
    };
    let mut map = serde_json::Map::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if let Some((key, value)) = line.split_once('=') {
            map.insert(key.trim().to_string(), Value::from(value.trim()));
        }
    }
    Value::Object(map)
}
