//! 蒸汽锤验证：用二档大型蒸汽机（整件 3×2×2）经变速箱带动蒸汽锤（二档），
//! 实跑砸矿（`sized_zinc`）与锻杆（`rod_steel`）两类工序。
//! 机器、水桶、煤与原料开作弊发下，验证整件蒸汽机配传动轴/变速箱带得动二档蒸汽机器。

mod plan;

use self::plan::{cell_of, plan_rig, step_limit, HammerRig};
use crate::bot::{Bot, Stuck};
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, Body, Coord};

/// 发下去的整套设备与原料（含两份任务对应工序的料）。
const KIT: [(&str, u32); 10] = [
    ("steam_engine_t2", 1),
    ("steam_hammer_t2", 1),
    ("boiler_small_t0", 1),
    ("water_pump_t0", 1),
    ("gearbox", 1),
    ("fluid_pipe", 3),
    ("coal", 16),
    ("zinc_ore", 4),
    ("ingot_steel", 8),
    ("iron_pick", 1),
];

/// 依次在蒸汽锤上跑的两道工序：`(产物, 份数, 期望至少件数)`。
const STEPS: [(&str, u32, u32); 2] = [("sized_zinc", 1, 6), ("rod_steel", 8, 8)];

impl Bot {
    /// 搭建二档蒸汽机带动蒸汽锤的台位，依次跑通砸矿与锻杆，返回总产件数。
    pub(super) fn run_steam_hammer(&mut self) -> Result<u32, Stuck> {
        self.peaceful()?;
        self.skip_night_wait = true;
        self.give("bucket_water", 1)?;
        self.give("bucket", 1)?;
        self.give("dirt", 16)?;
        for (item, n) in KIT {
            self.give(item, n)?;
            self.book.mark_stocked(&self.items, item);
        }
        let cells = self.engine_footprint("steam_engine_t2");
        let rig = plan_rig(&cells)?;
        let origin = self.cell().offset([6, 0, 6]);
        let bulk: Vec<BlockPos> = cells
            .iter()
            .copied()
            .filter(|&c| c != [0, 0, 0])
            .map(|c| cell_of(origin, c))
            .collect();
        self.lay_hammer_rig(origin, &rig, &bulk)?;
        let boiler = cell_of(origin, rig.boiler);
        let hammer = cell_of(origin, rig.hammer);
        self.face(boiler)?;
        self.insert(boiler, "coal", 16)?;
        let mut total = 0;
        let run = (|| {
            for (product, lots, want) in STEPS {
                let got = self.run_hammer_step(origin, &rig, hammer, product, lots, want)?;
                total += got;
                let msg = format!("steam_hammer_t2 出了 {got} 件 {product}");
                self.diary.note(msg.clone());
                if self.diary.loud {
                    eprintln!("  {msg}");
                }
            }
            Ok(total)
        })();
        for p in &bulk {
            self.mine.remove(&[p.x, p.y, p.z]);
        }
        run
    }

    fn engine_footprint(&self, key: &str) -> Vec<[i32; 3]> {
        let block = self.items.id(key).and_then(|i| self.bindings().block_of(i));
        let mut out = vec![[0, 0, 0]];
        if let Some(Body::Home(cells)) = block.and_then(|b| self.game.registry().body(b)) {
            out.extend(cells.iter().map(|c| c.at));
        }
        out
    }

    fn lay_hammer_rig(
        &mut self,
        origin: BlockPos,
        rig: &HammerRig,
        bulk: &[BlockPos],
    ) -> Result<(), Stuck> {
        let pit = cell_of(origin, rig.pump).offset([0, -1, 0]);
        if self.is_solid(pit) {
            self.reach(pit)?;
            self.break_cell(pit)?;
        }
        for &(item, d) in &rig.pieces {
            let at = cell_of(origin, d);
            if item == "steam_engine_t2" {
                self.place_north_body(item, at)?;
                for p in bulk {
                    self.mine.insert([p.x, p.y, p.z]);
                }
            } else if item == "water_pump_t0" {
                self.pour_pit(pit)?;
                self.place_at(item, at)?;
            } else {
                self.place_firmly(item, at)?;
            }
        }
        Ok(())
    }

    fn place_north_body(&mut self, item: &str, at: BlockPos) -> Result<(), Stuck> {
        let goal = crate::path::mid(at.offset([0, 0, -3]));
        self.go(goal, &move |_, p| {
            p.x == at.x && p.y >= at.y && (at.z - 3..=at.z - 2).contains(&p.z)
        })?;
        self.place_at(item, at)?;
        self.wait(1.0);
        let id = self.id(item)?;
        let expected = self.bindings().block_of(id);
        if self.game.block(at) != expected {
            return Err(format!("{item} 没按朝北摆下，现在是 {}", self.name(at)));
        }
        Ok(())
    }

    fn pour_pit(&mut self, at: BlockPos) -> Result<(), Stuck> {
        if self.wet(at) {
            return Ok(());
        }
        let chunk_of = |p: BlockPos| [p.x.div_euclid(16), p.y.div_euclid(16), p.z.div_euclid(16)];
        let d = crate::power::FLAT
            .into_iter()
            .find(|d| chunk_of(at.offset(*d)) == chunk_of(at) && self.is_solid(at.offset(*d)))
            .ok_or("水坑四周没有同区块坑壁")?;
        let wall = at.offset(d);
        let point = crate::path::mid(at) + glam::Vec3::new(d[0] as f32, 0.4, d[2] as f32) * 0.5;
        self.go(crate::path::mid(at), &move |bot, p| {
            let eye = crate::gather::eye_at(p);
            let far = point.distance(eye);
            if !(1.2..4.0).contains(&far) || p.y <= at.y || (p.x, p.z) == (at.x, at.z) {
                return false;
            }
            let hit = bot.game.pick_far(eye, (point - eye) / far, far + 0.2);
            let down = (eye.y - (at.y + 1) as f32) / (eye.y - point.y);
            let mouth = eye + (point - eye) * down;
            let through = BlockPos::new(mouth.x.floor() as Coord, at.y, mouth.z.floor() as Coord);
            hit.map(|[x, y, z]| BlockPos::new(x, y, z)) == Some(wall) && through == at
        })?;
        self.aim(point);
        self.hold("bucket_water")?;
        self.tick(FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        });
        self.settle();
        self.await_server();
        if !self.wet(at) {
            return Err(format!("水倒不进 {},{},{}", at.x, at.y, at.z));
        }
        Ok(())
    }

    fn run_hammer_step(
        &mut self,
        origin: BlockPos,
        rig: &HammerRig,
        hammer: BlockPos,
        product: &str,
        lots: u32,
        want: u32,
    ) -> Result<u32, Stuck> {
        let ways = self.book.ways(product);
        let way = ways
            .iter()
            .find(|w| w.station() == Some("steam_hammer_t2"))
            .cloned()
            .ok_or_else(|| format!("steam_hammer_t2 出不了 {product}"))?;
        let before = self.have(product);
        self.face(hammer)?;
        self.collect(hammer)?;
        self.unload(hammer)?;
        self.choose(hammer, &way, &way.inputs)?;
        for (k, c) in &way.inputs {
            self.insert(hammer, k, c * lots)?;
        }
        let limit = step_limit(way.secs, lots);
        let mut spent = 0.0;
        loop {
            self.wait(2.0);
            spent += 2.0;
            let made: u32 = self.window(hammer).map_or(0, |w| {
                w.outputs
                    .iter()
                    .filter(|(k, _)| k == product)
                    .map(|(_, n)| *n)
                    .sum()
            });
            if made >= want {
                self.collect(hammer)?;
                self.unload(hammer)?;
                return Ok(self.have(product).saturating_sub(before));
            }
            if spent >= limit {
                let diag = self.hammer_diag(origin, rig);
                return Err(format!(
                    "steam_hammer_t2 做 {product} 等了 {spent:.0} 秒只出 {made}/{want} 件。{diag}"
                ));
            }
        }
    }

    fn hammer_diag(&mut self, origin: BlockPos, rig: &HammerRig) -> String {
        let mut parts = Vec::new();
        for (tag, d) in [
            ("boiler", rig.boiler),
            ("engine", rig.engine),
            ("hammer", rig.hammer),
        ] {
            let at = cell_of(origin, d);
            let _ = self.face(at);
            if let Some(w) = self.window(at) {
                let tanks: Vec<_> = w.tanks.iter().map(|t| (&t.fluid, t.amount)).collect();
                let status = self.game.window_status(&w, &self.items);
                parts.push(format!(
                    "{tag} 进{:?} 出{:?} 罐{tanks:?} {status}",
                    w.inputs, w.outputs
                ));
            } else {
                parts.push(format!("{tag} 没有窗口"));
            }
        }
        parts.join("；")
    }
}
