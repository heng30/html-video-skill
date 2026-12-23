use anyhow::{Context, Result, bail};
use serde_json::Value;

/// 一个动效镜头覆盖的句子区间。
pub struct Segment {
    pub start_ms: i64,
    pub end_ms: i64,
}

/// 把 `{from,to}` 区间表摊到语音时间轴上：首段从 0 开始，每段在首句开口前
/// `lead_ms` 切入，末段延到整轨结束。`sentences` 是 `voice/timeline.json` 的句子数组。
pub fn segments(ranges: &[Value], sentences: &[Value], total_ms: i64, lead_ms: i64) -> Result<Vec<Segment>> {
    if ranges.is_empty() {
        bail!("no segments in the timeline");
    }
    let mut expected_from = 1i64;
    for range in ranges {
        let from = range["from"].as_i64().unwrap_or(0);
        let to = range["to"].as_i64().unwrap_or(0);
        if from != expected_from {
            bail!("sentence ranges not contiguous: expected from={expected_from}, got {from}");
        }
        if to < from {
            bail!("segment to is less than from: {range}");
        }
        expected_from = to + 1;
    }
    if expected_from != sentences.len() as i64 + 1 {
        bail!(
            "ranges do not cover all sentences (covered {}, of {})",
            expected_from - 1,
            sentences.len()
        );
    }

    let mut starts: Vec<i64> = Vec::with_capacity(ranges.len());
    for (pos, range) in ranges.iter().enumerate() {
        if pos == 0 {
            starts.push(0);
            continue;
        }
        let from = range["from"].as_i64().unwrap_or(1) as usize;
        let start_ms = sentences[from - 1]["start_ms"].as_i64().unwrap_or(0);
        let start = (start_ms - lead_ms).max(starts[pos - 1] + 100);
        starts.push(start);
    }

    let mut ends: Vec<i64> = starts[1..].to_vec();
    ends.push(total_ms);
    if starts.iter().zip(&ends).any(|(start, end)| end <= start) {
        bail!("non-positive segment duration in timeline");
    }

    Ok(ranges
        .iter()
        .enumerate()
        .map(|(pos, _)| Segment {
            start_ms: starts[pos],
            end_ms: ends[pos],
        })
        .collect())
}

pub fn read_timeline(root: &std::path::Path) -> Result<(Vec<Value>, i64)> {
    let path = root.join("voice/timeline.json");
    let data = crate::text::read_json(&path)
        .with_context(|| format!("cannot read {}", path.display()))?;
    let sentences = data["sentences"].as_array().cloned().unwrap_or_default();
    if sentences.is_empty() {
        bail!("no sentences in voice/timeline.json");
    }
    let total_ms = data["total_ms"].as_i64().unwrap_or(0);
    Ok((sentences, total_ms))
}
