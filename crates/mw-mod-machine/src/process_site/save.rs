//! 工艺结构宿主存档：版本、条目数，每台控制器记录位置、蓝图编号、成形状态、
//! 朝向、伸缩层数、是否曾经成形、耗材缓冲、已扣批序与全部口位坐标。
//!
//! 机器及口位缓冲仍由 `machines` 域保存。分格罐的独立储液格在这里保存。

use super::{PortEntry, ProcessSite, ProcessStall, Unit};
use mw_runtime::{Reader, Writer};
use mw_structure::{Facing, PortKind};
use std::collections::BTreeMap;

const VERSION: u8 = 2;

fn kind_to_u8(kind: PortKind) -> u8 {
    match kind {
        PortKind::ItemIn => 0,
        PortKind::ItemOut => 1,
        PortKind::FluidIn => 2,
        PortKind::FluidOut => 3,
        PortKind::Power => 4,
        PortKind::Supply => 5,
        PortKind::Exhaust => 6,
    }
}

fn kind_from_u8(raw: u8) -> Result<PortKind, String> {
    Ok(match raw {
        0 => PortKind::ItemIn,
        1 => PortKind::ItemOut,
        2 => PortKind::FluidIn,
        3 => PortKind::FluidOut,
        4 => PortKind::Power,
        5 => PortKind::Supply,
        6 => PortKind::Exhaust,
        _ => return Err(format!("未知工艺结构口位类型 {raw}")),
    })
}

fn facing_to_u8(facing: Facing) -> u8 {
    Facing::ALL.iter().position(|&f| f == facing).unwrap_or(0) as u8
}

fn facing_from_u8(raw: u8) -> Result<Facing, String> {
    Facing::ALL
        .get(usize::from(raw))
        .copied()
        .ok_or_else(|| format!("未知工艺结构朝向 {raw}"))
}

impl ProcessSite {
    /// 编码全部工艺结构控制器的运行元数据。
    pub fn save(&self) -> Vec<u8> {
        let units = self.shared.read().unwrap_or_else(|e| e.into_inner());
        let mut w = Writer::new();
        w.u8(VERSION).u32(units.units.len() as u32);
        for (&pos, u) in &units.units {
            let spec = &self.specs[u.spec_idx];
            let flags = u8::from(u.formed) | (u8::from(u.ever_formed) << 1);
            w.pos(pos)
                .str(spec.blueprint_id)
                .u8(flags)
                .u8(facing_to_u8(u.facing))
                .u32(u.segments)
                .u32(u.supply_buf)
                .u32(u.supply_owed)
                .u64(u.last_seq)
                .u32(u.ports.len() as u32);
            for p in &u.ports {
                w.pos(p.pos).u8(kind_to_u8(p.kind)).u8(p.index);
            }
            if let Some(forming) = &u.forming {
                forming.save(&mut w);
            }
            super::compartment_tank::save(&mut w, u, &units.fluid_keys);
            if let Some(tower) = &u.extractor {
                tower.save(&mut w);
            }
            if let Some(reactor) = &u.reactor {
                w.u32(reactor.ceiling).u64(reactor.millidegrees());
            }
        }
        w.finish()
    }

    /// 读回工艺结构控制器状态；格式错误、版本不符、重复位置或未知蓝图时整份拒绝。
    /// 保留读档时先从世界登记且没有对应存档条目的 T1 分格罐。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let mut r = Reader::new(bytes);
        let version = r.u8()?;
        if !matches!(version, 1 | VERSION) {
            return Err(format!("不支持的工艺结构存档版本 {version}"));
        }
        let count = r.u32()? as usize;
        let saved_state = self.shared.read().unwrap_or_else(|e| e.into_inner());
        let mut loaded = BTreeMap::new();
        for _ in 0..count {
            let pos = r.pos()?;
            let bp_id = r.str()?;
            let spec_idx = self
                .specs
                .iter()
                .position(|s| s.blueprint_id == bp_id)
                .ok_or_else(|| format!("未知工艺结构蓝图 {bp_id}"))?;
            let flags = r.u8()?;
            if flags > 3 {
                return Err("工艺结构状态标记无效".into());
            }
            let formed = flags & 1 != 0;
            let ever_formed = flags & 2 != 0;
            let facing = facing_from_u8(r.u8()?)?;
            let segments = r.u32()?;
            let supply_buf = r.u32()?;
            let supply_owed = r.u32()?;
            let last_seq = r.u64()?;
            let port_count = r.u32()? as usize;
            let mut ports = Vec::new();
            for _ in 0..port_count {
                let p_pos = r.pos()?;
                let kind = kind_from_u8(r.u8()?)?;
                let index = r.u8()?;
                ports.push(PortEntry {
                    pos: p_pos,
                    kind,
                    index,
                    machine: None,
                });
            }
            let energy_port = ports
                .iter()
                .find(|p| p.kind == PortKind::Power)
                .map(|p| p.pos);
            let spec = &self.specs[spec_idx];
            let meta = &self.meta[spec_idx];
            let mut forming = meta.forming.clone().map(super::forming::Forming::new);
            if version >= 2 {
                if let Some(forming) = &mut forming {
                    forming.load(&mut r)?;
                }
            }
            let unit = Unit {
                assembly: meta
                    .assembly
                    .clone()
                    .map(super::segmented_assembly::Assembly::new),
                tower_outlets: meta.tower_outlets.clone(),
                spec_idx,
                compartments: super::compartment_tank::load(&mut r, spec, &saved_state.fluid_keys)?,
                ctrl_id: None,
                ctrl_machine: None,
                formed,
                ever_formed,
                facing,
                segments,
                cap: (spec.cap)(segments),
                ports,
                energy_port,
                energy_node: None,
                supply_item: meta.supply_item,
                supply_per_batch: spec.supply_per_batch,
                supply_buf,
                supply_owed,
                last_seq,
                accepted_inputs: meta.accepted_inputs.clone(),
                forming,
                stall: if formed {
                    ProcessStall::None
                } else {
                    ProcessStall::Unformed
                },
                issues: Vec::new(),
                extractor: if spec.blueprint_id == super::deposit_extractor::SPEC.blueprint_id {
                    Some(if version == VERSION {
                        super::deposit_extractor::Tower::load(&mut r)?
                    } else {
                        super::deposit_extractor::Tower::default()
                    })
                } else {
                    None
                },
                reactor: {
                    let mut reactor = super::reactor::Reactor::for_blueprint(spec.blueprint_id);
                    if let Some(reactor) = reactor.as_mut().filter(|_| version >= 2) {
                        reactor.restore_temperature(r.u32()?, r.u64()?)?;
                    }
                    reactor
                },
            };
            if loaded.insert(pos, unit).is_some() {
                return Err("工艺结构存档控制器位置重复".into());
            }
        }
        if !r.is_empty() {
            return Err("工艺结构存档末尾有多余字节".into());
        }
        drop(saved_state);
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        // Callers may have already registered controllers from the restored world.
        for (pos, unit) in std::mem::take(&mut shared.units) {
            if unit.compartments.is_some() {
                loaded.entry(pos).or_insert(unit);
            }
        }
        shared.units = loaded;
        shared.last_transfer_ms = u64::MAX;
        Ok(())
    }
}
