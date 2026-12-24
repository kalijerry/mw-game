//! 从 `query` 拆出：`find`、`events`、`parse_cell` 等。

use super::*;

/// 处理 `agent.find`。
pub fn find(s: &Session, req: &Value) -> Value {
    let Some(name) = req.get("block").and_then(Value::as_str) else {
        return err("缺少 block 字符串参数");
    };
    let radius = req.get("radius").and_then(Value::as_i64).unwrap_or(16);
    if !(1..=64).contains(&radius) {
        return err("radius 必须在 1..=64 范围内");
    }
    let reg = s.game.registry();
    let target = reg.lookup(name).or_else(|| {
        (!name.contains(':'))
            .then(|| reg.lookup(&format!("base:{name}")))
            .flatten()
    });
    let Some(target) = target else {
        return err(&format!("未知方块：{name}"));
    };
    let foot = s.game.player().body.pos;
    let cx = foot.x.floor() as Coord;
    let cy = foot.y.floor() as Coord;
    let cz = foot.z.floor() as Coord;
    let r = radius as Coord;
    let r2 = (r as i64) * (r as i64);
    let mut hits: Vec<(i64, [Coord; 3])> = Vec::new();
    for x in (cx - r)..=(cx + r) {
        for z in (cz - r)..=(cz + r) {
            let dx = i64::from(delta(x, cx));
            let dz = i64::from(delta(z, cz));
            if dx * dx + dz * dz > r2 {
                continue;
            }
            for y in (cy - r)..=(cy + r) {
                let dy = i64::from(delta(y, cy));
                let d2 = dx * dx + dy * dy + dz * dz;
                if d2 > r2 {
                    continue;
                }
                if s.game.block(BlockPos::new(x, y, z)) == Some(target) {
                    hits.push((d2, [x, y, z]));
                }
            }
        }
    }
    hits.sort_by_key(|&(d2, p)| (d2, p));
    hits.truncate(MAX_FIND_RESULTS);
    let positions: Vec<Value> = hits.into_iter().map(|(_, p)| json!(p)).collect();
    json!({"ok": true, "block": name, "positions": positions})
}

/// 处理 `agent.events`。
pub fn events(s: &Session, req: &Value) -> Value {
    let since = req.get("since").and_then(Value::as_u64).unwrap_or(0);
    let list: Vec<Value> = s
        .events
        .since(since)
        .into_iter()
        .map(|e| e.to_json())
        .collect();
    json!({
        "ok": true,
        "last_seq": s.events.last_seq(),
        "dropped": s.events.dropped(),
        "events": list,
    })
}

/// 解析 `[x, y, z]` JSON 数组。
pub fn parse_cell(v: &Value) -> Option<[Coord; 3]> {
    let a = v.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some([a[0].as_i64()?, a[1].as_i64()?, a[2].as_i64()?])
}

/// 构造统一错误应答。
pub fn err(msg: &str) -> Value {
    json!({"ok": false, "error": msg})
}

pub(super) fn face_name(n: [Coord; 3]) -> &'static str {
    match n {
        [1, 0, 0] => "+x",
        [-1, 0, 0] => "-x",
        [0, 1, 0] => "+y",
        [0, -1, 0] => "-y",
        [0, 0, 1] => "+z",
        [0, 0, -1] => "-z",
        _ => "unknown",
    }
}
