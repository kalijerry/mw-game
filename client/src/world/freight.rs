//! A local source and sink connected by editable, finite item pipes. The world
//! owns geometry and reach checks. Cargo and item transfers live in mw-factory.
use super::{grid, next_revision, Block, Cell, Factory, Vec3, World};
pub use mw_factory::freight::Kind as PipeKind;
use mw_factory::freight::{Freight, SINK_CAPACITY};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const SOURCE: Cell = [-3, 0, 0];
const SINK: Cell = [3, 0, 0];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FreightSave {
    freight_version: u32,
    transport: String,
    eye: [f32; 3],
    yaw: f32,
    pitch: f32,
    flying: bool,
}

impl World {
    pub fn transport() -> Self {
        let mut world =
            Self::from_freight(Freight::default()).expect("valid initial freight layout");
        world.home();
        // Show a loaded line on entry. No inventory is seeded outside the ledger.
        world.advance(4_250);
        world
    }

    pub fn freight(&self) -> Option<&Freight> {
        self.freight.as_ref()
    }

    fn from_freight(cargo: Freight) -> Result<Self, String> {
        let mut cells = grid::island(false);
        cells.insert(SOURCE, Block::Press);
        cells.insert(SINK, Block::Warehouse);
        for (pos, _, _, _) in cargo.pipes() {
            if !grid::inside(pos) || cells.insert(pos, Block::Pipe).is_some() {
                return Err("管件与固定场景冲突".into());
            }
        }
        for (pos, _, _) in cargo.drops() {
            if !grid::inside(pos) || cells.contains_key(&pos) {
                return Err("掉落物位置无效".into());
            }
        }
        let mut world = Self::from_grid(cells, Factory::default(), false);
        world.freight = Some(cargo);
        world.reroute();
        Ok(world)
    }

    fn reroute(&mut self) {
        self.transfer = self.freight().expect("freight mode").route(SOURCE, SINK);
        self.revision = next_revision();
        self.advance_freight(0);
    }

    pub(super) fn advance_freight(&mut self, ms: u32) {
        if let Some(cargo) = &mut self.freight {
            let path = &self.transfer;
            let route = if path.len() > 2 {
                &path[1..path.len() - 1]
            } else {
                &[]
            };
            cargo.advance(ms, route);
        }
    }

    /// Pickup is a player action, independent of rendering and transport speed.
    pub(super) fn pickup_nearby(&mut self) {
        let Some(cargo) = &mut self.freight else {
            return;
        };
        let center = self.eye - Vec3::Y * 0.96;
        let mut nearby = Vec::new();
        for (pos, _, _) in cargo.drops() {
            let point = Vec3::from_array(pos.map(|n| n as f32 + 0.5));
            if center.distance_squared(point) <= 1.65 * 1.65 {
                nearby.push(pos);
            }
        }
        for pos in nearby {
            cargo.pickup(pos);
        }
    }

    pub fn use_pipe(
        &mut self,
        remove: bool,
        kind: PipeKind,
        place_only: bool,
    ) -> Result<String, String> {
        let (hit, adjacent) = self.ray().ok_or("请靠近货箱或管件")?;
        let cargo = self.freight.as_mut().ok_or("当前不是物流试场")?;
        let note = if remove {
            cargo.remove(hit)?;
            self.blocks.remove(&hit);
            "已拆管，走近拾取掉落物".to_owned()
        } else if !place_only && hit == SOURCE {
            let count = cargo.feed();
            self.advance_freight(0);
            return Ok(format!("已放入发货箱 {count} 件"));
        } else if !place_only && hit == SINK {
            let count = cargo.unload();
            self.advance_freight(0);
            return Ok(format!("已从收货箱取出 {count} 件"));
        } else {
            if !grid::inside(adjacent)
                || self.blocks.contains_key(&adjacent)
                || self.intersects(adjacent)
            {
                return Err("此处无法放置管件".into());
            }
            self.freight.as_mut().unwrap().place(adjacent, kind)?;
            self.blocks.insert(adjacent, Block::Pipe);
            format!("已放置管件　额定 {} 件/秒", kind.rate())
        };
        self.reroute();
        Ok(note)
    }

    pub(super) fn freight_view(&self, cargo: &Freight) -> Value {
        let mut rate = None;
        let mut transit = 0;
        let mut active_cargo = 0;
        let mut target_rate = 0;
        let mut target_cargo = 0;
        let aim = self.target();
        let mut target = match aim {
            Some(SOURCE) => "source",
            Some(SINK) => "sink",
            _ => "other",
        };
        for (pos, kind, count, _) in cargo.pipes() {
            transit += count;
            if self.transfer.contains(&pos) {
                active_cargo += count;
                rate = Some(kind.rate().min(rate.unwrap_or(u32::MAX)));
            }
            if aim == Some(pos) {
                target = if kind == PipeKind::Open {
                    "open"
                } else {
                    "sealed"
                };
                target_rate = kind.rate();
                target_cargo = count;
            }
        }
        json!({
            "now_ms": cargo.now_ms(),
            "freight": {
                "source": cargo.source(), "sink": cargo.sink(), "capacity": SINK_CAPACITY,
                "transit": transit, "loose": cargo.loose(), "packed": cargo.packed(),
                "open": cargo.spares(PipeKind::Open), "sealed": cargo.spares(PipeKind::Sealed),
                "drops": cargo.drops().count(), "ground": cargo.drops().map(|d|d.2).sum::<u32>(),
                "rate": rate.unwrap_or(0), "segments": self.transfer.len().saturating_sub(2),
                "active_cargo": active_cargo, "open_rate": PipeKind::Open.rate(),
                "sealed_rate": PipeKind::Sealed.rate(), "target_rate": target_rate, "target_cargo": target_cargo, "target":target,
            }
        })
    }

    pub(super) fn save_freight(&self, cargo: &Freight) -> String {
        serde_json::to_string(&FreightSave {
            freight_version: 1,
            transport: cargo.save(),
            eye: self.eye.to_array(),
            yaw: self.yaw,
            pitch: self.pitch,
            flying: self.flying,
        })
        .expect("finite camera and validated freight")
    }

    pub(super) fn restore_freight(text: &str) -> Option<Result<Self, String>> {
        serde_json::from_str(text).ok().map(Self::load_freight)
    }

    fn load_freight(save: FreightSave) -> Result<Self, String> {
        if save.freight_version != 1 {
            return Err("未知的物流试场版本".into());
        }
        let cargo = Freight::restore(&save.transport)?;
        let mut world = Self::from_freight(cargo.clone())?;
        let eye = Vec3::from_array(save.eye);
        if world.collides(eye)
            || !save.yaw.is_finite()
            || !save.pitch.is_finite()
            || save.pitch.abs() > std::f32::consts::FRAC_PI_2
            || world.freight() != Some(&cargo)
        {
            return Err("物流试场位置或运输记录无效".into());
        }
        world.eye = eye;
        world.yaw = save.yaw;
        world.pitch = save.pitch;
        world.flying = save.flying;
        Ok(world)
    }
}

#[cfg(test)]
mod tests;
