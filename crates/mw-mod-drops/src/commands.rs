//! 世界掉落物运行时命令解析与执行。

use crate::system::DropsSystem;
use crate::{DropCollected, DropsStage};
mod exec_single_ops;
pub(crate) use exec_single_ops::check_stage;
use exec_single_ops::exec_single;

fn next_num<T: std::str::FromStr>(
    parts: &mut std::str::SplitAsciiWhitespace<'_>,
    name: &str,
) -> Result<T, String> {
    parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("参数 {name} 缺失或非法"))
}

fn ensure_end(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<(), String> {
    if parts.next().is_some() {
        return Err("命令包含多余参数".into());
    }
    Ok(())
}

fn mm_to_m(mm: i32) -> f32 {
    mm as f32 / 1000.0
}

fn parse_pos(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<[f64; 3], String> {
    let mm = |v: i64| v as f64 / 1000.0;
    Ok([
        mm(next_num(parts, "x_mm")?),
        mm(next_num(parts, "y_mm")?),
        mm(next_num(parts, "z_mm")?),
    ])
}

fn parse_loc<'a>(
    parts: &mut std::str::SplitAsciiWhitespace<'a>,
) -> Result<(&'a str, Option<u32>, &'a str), String> {
    let dim = parts.next().ok_or("参数 dim 缺失")?;
    let space = match next_num::<u8>(parts, "space_tag")? {
        0 => None,
        1 => Some(next_num::<u32>(parts, "space_id")?),
        _ => return Err("参数 space_tag 非法".into()),
    };
    let frame = parts.next().ok_or("参数 frame 缺失")?;
    ensure_end(parts)?;
    if dim.is_empty() || frame.is_empty() {
        return Err("空间标识非法".into());
    }
    Ok((dim, space, frame))
}

fn parse_vel(parts: &mut std::str::SplitAsciiWhitespace<'_>) -> Result<[f32; 3], String> {
    Ok([
        mm_to_m(next_num(parts, "vx_mm")?),
        mm_to_m(next_num(parts, "vy_mm")?),
        mm_to_m(next_num(parts, "vz_mm")?),
    ])
}

fn parse_single(line: &str) -> Result<(&str, usize), String> {
    let mut parts = line.split_ascii_whitespace();
    let op = parts.next().ok_or("掉落物命令不能为空")?;
    let need = match op {
        "spawn" | "spawn_in" => {
            let _ = (parse_pos(&mut parts)?, parse_vel(&mut parts)?);
            let _item: u32 = next_num(&mut parts, "item")?;
            let count: u32 = next_num(&mut parts, "count")?;
            let _delay: u32 = next_num(&mut parts, "delay_ms")?;
            if op == "spawn_in" {
                let _ = parse_loc(&mut parts)?;
            } else {
                ensure_end(&mut parts)?;
            }
            if count == 0 {
                return Err("掉落物数量必须大于 0".into());
            }
            1
        }
        "move_loc" => {
            let _: u64 = next_num(&mut parts, "id")?;
            let _ = (
                parse_pos(&mut parts)?,
                parse_vel(&mut parts)?,
                parse_loc(&mut parts)?,
            );
            0
        }
        _ => return Ok((op, 0)),
    };
    Ok((op, need))
}

/// 预检单条或多行 `spawn`/`spawn_in` 命令（不修改任何状态）。
pub(crate) fn preflight_cmd(sys: &DropsSystem, payload: &[u8]) -> Result<(), String> {
    if payload.first() == Some(&crate::stage::VERSION) {
        let stage = <DropsStage as mw_runtime::action::Stage>::decode(payload)?;
        return check_stage(sys, &stage);
    }
    let text = std::str::from_utf8(payload).map_err(|_| "掉落物命令须为 UTF-8")?;
    let mut need_piles = 0usize;
    let lines: Vec<&str> = text.split('\n').collect();
    for &line in &lines {
        let (op, need) = parse_single(line)?;
        if lines.len() > 1 && !matches!(op, "spawn" | "spawn_in" | "move_loc") {
            return Err("多行掉落物命令仅支持 spawn、spawn_in 与 move_loc".into());
        }
        if op == "move_loc" {
            let id: u64 = line
                .split_ascii_whitespace()
                .nth(1)
                .and_then(|s| s.parse().ok())
                .ok_or("参数 id 缺失或非法")?;
            if sys.drops.get(id).is_none() {
                return Err(format!("掉落物 {id} 不存在"));
            }
        }
        need_piles = need_piles.saturating_add(need);
    }
    let room = sys.drops.params.cap.saturating_sub(sys.drops.len());
    if need_piles > room {
        return Err("掉落物生成失败或场内数量已达上限".into());
    }
    Ok(())
}

pub(crate) fn exec_cmd(
    sys: &mut DropsSystem,
    now_ms: u64,
    payload: &[u8],
) -> Result<Vec<u8>, String> {
    let text = std::str::from_utf8(payload).map_err(|_| "掉落物命令须为 UTF-8")?;
    if text.contains('\n') {
        preflight_cmd(sys, payload)?;
        let mut last = Vec::new();
        for line in text.split('\n') {
            last = exec_single(sys, now_ms, line)?;
        }
        return Ok(last);
    }
    exec_single(sys, now_ms, text)
}
