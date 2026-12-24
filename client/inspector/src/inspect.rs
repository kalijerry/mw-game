//! 方块、生物与掉落物检查快照解析与 `mw-diag/1` 文本导出。

use mw_optrace::history::{
    report, ChangeCause, ChangeRecord, DropInspect, HistoryTarget, InspectSnapshot, MobInspect,
};
use mw_optrace::text::{Header, Limits, Redactor};

/// 调试器窗口当前打开的检查视图状态。
#[derive(Clone, Debug)]
pub struct Inspect {
    /// 快照数据。
    pub snapshot: InspectSnapshot,
    /// 来源过滤（`None` 表示全部）。
    pub cause_filter: Option<&'static str>,
}

impl Inspect {
    /// 从二进制解码的快照创建视图。
    pub fn new(snapshot: InspectSnapshot) -> Self {
        Self {
            snapshot,
            cause_filter: None,
        }
    }

    /// 从运行中游戏返回的 `mw-diag/1` 文本解析 `== inspect ==` 与 `== history ==` 分节。
    pub fn from_diag_text(text: &str) -> Result<Self, String> {
        let mut section = "";
        let mut snap: Option<InspectSnapshot> = None;
        let mut history = Vec::new();
        for raw in text.lines() {
            let line = raw.trim();
            if let Some(sec) = line.strip_prefix("== ").and_then(|s| s.strip_suffix(" ==")) {
                section = sec;
                continue;
            }
            if section == "inspect" {
                let mut parts = line.split_whitespace();
                let kind = parts.next().unwrap_or("");
                let fields = parse_fields(line);
                if fields.get("no_data") == Some("true") {
                    continue;
                }
                match kind {
                    "block" => {
                        let pos = fields
                            .get("pos")
                            .and_then(parse_pos_i64)
                            .unwrap_or([0, 0, 0]);
                        let game_ms = fields.get("game_ms").and_then(parse_ms).unwrap_or(0);
                        let mut s = InspectSnapshot::new(HistoryTarget::Block(pos), game_ms);
                        for (k, v) in fields.0 {
                            if !matches!(k.as_str(), "pos" | "game_ms" | "basis") {
                                s.state_lines.push((k, v));
                            }
                        }
                        snap = Some(s);
                    }
                    "mob" => {
                        let id = fields.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
                        let game_ms = fields.get("game_ms").and_then(parse_ms).unwrap_or(0);
                        let mut s = InspectSnapshot::new(HistoryTarget::Entity(id), game_ms);
                        let pos_mm = fields
                            .get("pos")
                            .and_then(parse_pos_mm)
                            .unwrap_or([0, 0, 0]);
                        s.mob = Some(MobInspect {
                            id,
                            kind: fields.get("kind").unwrap_or("").to_owned(),
                            pos_mm,
                            vel_mm_s: [0, 0, 0],
                            hp: fields.get("hp").and_then(|v| v.parse().ok()),
                            max_hp: fields.get("max_hp").and_then(|v| v.parse().ok()),
                            cooldown_left_ms: fields
                                .get("cooldown")
                                .and_then(parse_ms)
                                .map(|v| v.min(u64::from(u32::MAX)) as u32),
                            target: fields.get("target").map(str::to_owned),
                            down: fields.get("down") == Some("true"),
                            hurt_seq: fields
                                .get("hurt_seq")
                                .and_then(|v| v.parse().ok())
                                .unwrap_or(0),
                            extra: Vec::new(),
                        });
                        snap = Some(s);
                    }
                    "drop" => {
                        let id = fields.get("id").and_then(|v| v.parse().ok()).unwrap_or(0);
                        let game_ms = fields.get("game_ms").and_then(parse_ms).unwrap_or(0);
                        let mut s = InspectSnapshot::new(HistoryTarget::Drop(id), game_ms);
                        let pos_mm = fields
                            .get("pos")
                            .and_then(parse_pos_mm)
                            .unwrap_or([0, 0, 0]);
                        s.drop = Some(DropInspect {
                            id,
                            item: fields
                                .get("item_id")
                                .and_then(|v| v.parse().ok())
                                .unwrap_or(0),
                            item_name: fields.get("item").unwrap_or("").to_owned(),
                            count: fields
                                .get("count")
                                .and_then(|v| v.parse().ok())
                                .unwrap_or(0),
                            pos_mm,
                            age_ms: fields.get("age").and_then(parse_ms).unwrap_or(0),
                            pickup_delay_ms: fields
                                .get("pickup_delay")
                                .and_then(parse_ms)
                                .unwrap_or(0),
                        });
                        snap = Some(s);
                    }
                    _ => {}
                }
            } else if section == "history" && line.starts_with("change ") {
                let fields = parse_fields(line);
                if fields.get("no_data") == Some("true") {
                    continue;
                }
                let seq = fields.get("seq").and_then(|v| v.parse().ok()).unwrap_or(0);
                let game_ms = fields.get("t").and_then(parse_ms).unwrap_or(0);
                let target = match fields.get("target") {
                    Some("mob") => HistoryTarget::Entity(
                        fields.get("id").and_then(|v| v.parse().ok()).unwrap_or(0),
                    ),
                    Some("drop") => HistoryTarget::Drop(
                        fields.get("id").and_then(|v| v.parse().ok()).unwrap_or(0),
                    ),
                    _ => HistoryTarget::Block(
                        fields
                            .get("pos")
                            .and_then(parse_pos_i64)
                            .unwrap_or([0, 0, 0]),
                    ),
                };
                let cause = match fields.get("cause") {
                    Some("player") => ChangeCause::Player {
                        player: fields
                            .get("player")
                            .and_then(|v| v.trim_start_matches('p').parse().ok())
                            .unwrap_or(0),
                        op: fields.get("op").and_then(|v| v.parse().ok()).unwrap_or(0),
                    },
                    Some("machine") => ChangeCause::Machine {
                        pos: fields
                            .get("from")
                            .and_then(parse_pos_i64)
                            .unwrap_or([0, 0, 0]),
                        kind: fields.get("action").unwrap_or("").to_owned(),
                    },
                    Some("blast") => ChangeCause::Blast {
                        owner: match fields.get("owner") {
                            Some("signal") | None => 0,
                            Some(s) => s.trim_start_matches('p').parse().unwrap_or(0),
                        },
                    },
                    Some("fluid") => ChangeCause::Fluid,
                    Some("physics") => ChangeCause::Physics,
                    _ => ChangeCause::System {
                        tag: fields.get("tag").and_then(|v| v.parse().ok()).unwrap_or(0),
                    },
                };
                history.push(ChangeRecord {
                    seq,
                    game_ms,
                    target,
                    cause,
                    detail: fields.get("detail").unwrap_or("").to_owned(),
                });
            }
        }
        let mut snapshot = snap.ok_or_else(|| {
            "当前游戏里没有钉住对象（请先按 F3+I 钉住方块/生物/掉落物）".to_owned()
        })?;
        snapshot.history = history;
        Ok(Self::new(snapshot))
    }
}

/// 导出为 `mw-diag/1` 文本，支持 `cause=blast` / `target=block` 筛选。
pub fn text(snap: &InspectSnapshot, raw_filters: &[String]) -> Result<String, String> {
    let mut filters = Vec::new();
    for raw in raw_filters {
        let Some((k, v)) = raw.split_once('=') else {
            return Err(format!("筛选参数须为 键=值：{raw}"));
        };
        filters.push((k.to_owned(), v.to_owned()));
    }
    let rep = report(snap, Header::default(), &filters);
    Ok(rep.render(&Limits::default(), &Redactor::default()))
}

struct Fields(Vec<(String, String)>);

impl Fields {
    fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

fn parse_fields(line: &str) -> Fields {
    let mut out = Vec::new();
    let rest = line.split_once(' ').map_or("", |(_, r)| r);
    let mut chars = rest.chars().peekable();
    while chars.peek().is_some() {
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
        let mut key = String::new();
        while let Some(&c) = chars.peek() {
            if c == '=' || c.is_whitespace() {
                break;
            }
            key.push(c);
            chars.next();
        }
        if chars.next() != Some('=') || key.is_empty() {
            continue;
        }
        let val = if chars.peek() == Some(&'"') {
            chars.next();
            let mut s = String::new();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    if let Some(esc) = chars.next() {
                        s.push(esc);
                    }
                } else if c == '"' {
                    break;
                } else {
                    s.push(c);
                }
            }
            s
        } else {
            let mut s = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() {
                    break;
                }
                s.push(c);
                chars.next();
            }
            s
        };
        out.push((key, val));
    }
    Fields(out)
}

fn parse_ms(raw: &str) -> Option<u64> {
    raw.trim_end_matches("ms").parse().ok()
}

fn parse_pos_i64(raw: &str) -> Option<[i64; 3]> {
    let inner = raw.strip_prefix('(')?.strip_suffix(')')?;
    let mut it = inner.split(',');
    let pos = [
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
    ];
    it.next().is_none().then_some(pos)
}

fn parse_pos_mm(raw: &str) -> Option<[i64; 3]> {
    let inner = raw.strip_prefix('(')?.strip_suffix(')')?;
    let mut it = inner.split(',');
    let f = |s: &str| s.parse::<f64>().ok().map(|v| (v * 1000.0).round() as i64);
    let pos = [f(it.next()?)?, f(it.next()?)?, f(it.next()?)?];
    it.next().is_none().then_some(pos)
}

#[cfg(test)]
mod tests;
