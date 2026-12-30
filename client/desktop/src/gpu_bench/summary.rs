//! 把 `gpu-bench.json` 归成给玩家看的几行：每种画面设置在各尺寸下的平均帧数。
//!
//! 帧数按各机位显卡整帧耗时中位数的平均算，只含画面，不含界面和游戏运算。单项开关不列。

use serde_json::Value;

/// 一种画面设置。`fps` 按尺寸从小到大排，缺的为 `None`。
#[derive(Debug, PartialEq)]
pub(crate) struct Row {
    /// `basic`、`low`、`medium`、`high`、`top`。
    pub tier: String,
    /// 渲染比例，百分比。
    pub scale: u32,
    pub own: bool,
    pub fps: Vec<Option<f64>>,
}

#[derive(Debug, PartialEq)]
pub(crate) struct Summary {
    pub adapter: String,
    /// 出现过的画面尺寸，从小到大。
    pub sizes: Vec<[u32; 2]>,
    pub rows: Vec<Row>,
}

struct Key {
    size: [u32; 2],
    tier: String,
    scale: u32,
    own: bool,
}

/// 遮挡剔除对比：每个机位关、开的帧数。
#[derive(Debug, PartialEq)]
pub(crate) struct Occlusion {
    pub adapter: String,
    /// 机位名和关、开的帧数。
    pub rows: Vec<(String, [Option<f64>; 2])>,
    /// 画面差异不超过关着连测两次的底噪为真；没核对成为空。
    pub same_picture: Option<bool>,
}

/// 底噪之外再容许这么多像素：缺一块区块是成千上万个。
const SLACK: u64 = 100;

/// 只认带画面核对的对比报告。开的那份没测成时对应格为空。
pub(crate) fn occlusion(json: &str) -> Option<Occlusion> {
    let root: Value = serde_json::from_str(json).ok()?;
    let series = root["series"].as_array()?;
    let checks = root["pixel_checks"].as_array()?;
    if checks.is_empty() {
        return None;
    }
    let mut rows: Vec<(String, [Option<f64>; 2])> = Vec::new();
    for s in series {
        let (station, case) = (s["station"].as_str()?, s["case"].as_str()?);
        let ms = s["ms"][super::stats::FRAME]["p50"].as_f64();
        let fps = ms.filter(|ms| *ms > 0.).map(|ms| 1000. / ms);
        if !rows.iter().any(|r| r.0 == station) {
            rows.push((station.to_owned(), [None, None]));
        }
        let row = rows.iter_mut().find(|r| r.0 == station)?;
        row.1[usize::from(case.ends_with("/cull"))] = fps;
    }
    let same = checks
        .iter()
        .all(|c| match (c["changed"].as_u64(), c["noise"].as_u64()) {
            (Some(changed), Some(noise)) => changed <= noise * 2 + SLACK,
            _ => false,
        });
    Some(Occlusion {
        adapter: root["adapter"].as_str().unwrap_or_default().to_owned(),
        rows,
        same_picture: Some(same),
    })
}

/// 读配置名，如 `3840x2160/high+glow/67%/own`；单项开关返回 `None`。
fn key(text: &str) -> Option<Key> {
    let mut parts = text.split('/');
    let (w, h) = parts.next()?.split_once('x')?;
    let tier = parts.next()?.trim_end_matches("+glow").to_owned();
    let mut key = Key {
        size: [w.parse().ok()?, h.parse().ok()?],
        tier,
        scale: 100,
        own: false,
    };
    for part in parts {
        match part.strip_suffix('%') {
            Some(n) => key.scale = n.parse().ok()?,
            None if part == "own" => key.own = true,
            None => return None,
        }
    }
    Some(key)
}

pub(crate) fn parse(json: &str) -> Result<Summary, String> {
    let root: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let series = root["series"].as_array().ok_or("报告里没有数据")?;
    let entries: Vec<(Key, Option<f64>)> = series
        .iter()
        .filter_map(|s| {
            let ms = s["ms"][super::stats::FRAME]["p50"].as_f64();
            Some((key(s["case"].as_str()?)?, ms))
        })
        .collect();
    let mut sizes: Vec<[u32; 2]> = entries.iter().map(|(k, _)| k.size).collect();
    sizes.sort_unstable();
    sizes.dedup();
    let mut rows: Vec<Row> = Vec::new();
    for (k, _) in &entries {
        let seen = rows
            .iter()
            .any(|r| (&r.tier, r.scale, r.own) == (&k.tier, k.scale, k.own));
        if seen {
            continue;
        }
        let fps = sizes.iter().map(|&size| {
            let same = entries.iter().filter(|(e, _)| {
                (e.size, &e.tier, e.scale, e.own) == (size, &k.tier, k.scale, k.own)
            });
            let ms: Vec<f64> = same.filter_map(|(_, ms)| *ms).collect();
            let mean = ms.iter().sum::<f64>() / ms.len() as f64;
            (mean > 0.).then(|| 1000. / mean)
        });
        rows.push(Row {
            tier: k.tier.clone(),
            scale: k.scale,
            own: k.own,
            fps: fps.collect(),
        });
    }
    let adapter = root["adapter"].as_str().unwrap_or_default().to_owned();
    Ok(Summary {
        adapter,
        sizes,
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(case: &str, ms: f64) -> String {
        format!(r#"{{"case":"{case}","ms":{{"frame":{{"p50":{ms}}}}}}}"#)
    }

    #[test]
    fn occlusion_rows_pair_off_and_on_and_judge_pixels_against_noise() {
        let one = |case: &str, ms: f64| {
            format!(r#"{{"station":"pool","case":"{case}","ms":{{"frame":{{"p50":{ms}}}}}}}"#)
        };
        let json = |changed: u32| {
            format!(
                r#"{{"adapter":"卡","series":[{},{}],"pixel_checks":[{{"changed":{changed},"noise":3}}]}}"#,
                one("2x2/top", 10.),
                one("2x2/top/cull", 5.)
            )
        };
        // 底噪 3：不超过两倍底噪加宽限算一致。
        let got = occlusion(&json(106)).unwrap();
        assert_eq!(got.rows, [("pool".to_owned(), [Some(100.), Some(200.)])]);
        assert_eq!(got.same_picture, Some(true));
        assert_eq!(occlusion(&json(107)).unwrap().same_picture, Some(false));
        assert_eq!(occlusion(r#"{"series":[],"pixel_checks":[]}"#), None);
    }

    #[test]
    fn rows_average_stations_and_skip_toggles() {
        let list = [
            series("3840x2160/high+glow/67%/own", 10.),
            series("2560x1440/high+glow/67%/own", 4.),
            series("2560x1440/high+glow/67%/own", 6.),
            series("2560x1440/high+glow/no_msaa", 1.),
            series("2560x1440/low", 2.),
            series("2560x1440/high+glow/67%", 8.),
        ];
        let json = format!(r#"{{"adapter":"卡","series":[{}]}}"#, list.join(","));
        let got = parse(&json).unwrap();
        assert_eq!(got.sizes, [[2560, 1440], [3840, 2160]]);
        assert_eq!(got.rows.len(), 3);
        assert_eq!(got.rows[0].fps, [Some(200.), Some(100.)]);
        assert!(got.rows[0].own && got.rows[0].scale == 67);
        assert_eq!(got.rows[1].fps, [Some(500.), None]);
        // 旧报告中同一比例的自研和通用成绩要分开算。
        assert!(!got.rows[2].own && got.rows[2].scale == 67);
        assert_eq!(got.rows[2].fps, [Some(125.), None]);
    }
}
