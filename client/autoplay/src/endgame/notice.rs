//! 权威服务端发来的终局通关通知与跃迁门页面回读。

use crate::bot::{Bot, Stuck};
use mw_packs::{SitePage, SiteValue};
use mw_world::BlockPos;

/// 通知的前缀。
pub const FACTORY_VICTORY_PREFIX: &str = "factory_victory:";

/// 解析权威服务端发来的 `factory_victory:<at_ms>:<medals_csv>` 系统通知。
pub fn parse_factory_victory_notice(text: &str) -> Option<(u64, Vec<String>)> {
    let rest = text.trim().strip_prefix(FACTORY_VICTORY_PREFIX)?;
    let (at_raw, medals_raw) = rest.split_once(':')?;
    let at_ms = at_raw.parse::<u64>().ok()?;
    let medals = medals_raw
        .split(',')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    Some((at_ms, medals))
}

pub(super) fn victory_since(told: &[String], first: usize) -> Result<Option<u64>, Stuck> {
    let mut received = told.iter().skip(first).filter_map(|text| {
        let (at, medals) = parse_factory_victory_notice(text)?;
        medals
            .iter()
            .any(|m| m == "base:medal_warp_gate")
            .then_some(at)
    });
    let first = received.next();
    if let Some(duplicate) = received.next() {
        return Err(format!(
            "重复收到跃迁门通关通知（再次收到 {duplicate} 毫秒的回执）"
        ));
    }
    Ok(first)
}

pub(super) fn gate_row<'a>(page: &'a SitePage, key: &str) -> Option<&'a str> {
    page.rows.iter().find_map(|(label, value)| {
        if label != key {
            return None;
        }
        match value {
            SiteValue::Text(text) => Some(text.as_str()),
            SiteValue::Key(text) => Some(text.as_ref()),
            _ => None,
        }
    })
}

impl Bot {
    pub(super) fn gate_page(&mut self, at: BlockPos) -> Result<SitePage, Stuck> {
        self.window(at)
            .and_then(|window| SitePage::decode(&window.page).ok())
            .filter(|page| page.kind == "warp_gate")
            .ok_or_else(|| format!("无法读取跃迁门页面（{},{},{}）", at.x, at.y, at.z))
    }

    pub(super) fn require_unlit_gate(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.face(at)?;
        let page = self.gate_page(at)?;
        if gate_row(&page, "endgame_state") == Some("warp_activated") {
            return Err("跃迁门已点亮，无法用旧存档的点火验收新通关回执".into());
        }
        Ok(())
    }

    pub(super) fn await_gate_ignition(&mut self, at: BlockPos, first: usize) -> Result<u64, Stuck> {
        // 校准、试点火与充能比等一条普通回话久得多。
        for _ in 0..30 {
            if self.frames_until(|l| !matches!(victory_since(&l.net.told, first), Ok(None))) {
                break;
            }
        }
        if let Some(receipt) = victory_since(&self.link.net.told, first)? {
            let page = self.gate_page(at)?;
            if gate_row(&page, "endgame_state") != Some("warp_activated") {
                return Err("收到通关通知时，当前跃迁门尚未点亮".into());
            }
            return Ok(receipt);
        }
        let page = self.gate_page(at)?;
        let state = gate_row(&page, "endgame_state").unwrap_or("未知");
        let sectors = gate_row(&page, "warp_sectors").unwrap_or("未知");
        let demand = gate_row(&page, "warp_demand").unwrap_or("未知");
        let charge = gate_row(&page, "warp_charge").unwrap_or("未知");
        Err(format!(
            "未收到跃迁门点火回执（状态 {state}，已校准扇区 {sectors}，充能 {charge}，门页需电每秒 {demand}）"
        ))
    }
}
