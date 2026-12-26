//! 只在实验模式把当前活动碎块送到显卡。原生计算失败时从调用前的位置继续本地动画。

use super::{CellVec, Chip, Quat, Vec3, MOST};
use mw_graphics::debris::{Body, Collider, Scene, MAX_BODIES, MAX_BOXES};
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Preview {
    checked: bool,
    active: Option<Active>,
}

struct Active {
    scene: Scene,
    limit: usize,
    bodies: Vec<Body>,
    boxes: Vec<Collider>,
    visited: HashSet<CellVec>,
    births: HashSet<CellVec>,
    peak: usize,
}

impl Preview {
    pub(super) fn limit(&self) -> usize {
        self.active.as_ref().map_or(MOST, |s| s.limit)
    }

    // 至少有一个可见碎块才加载设备。狭缝里很多方向会采到同一出生点，
    // 同一帧每个半格小立方只生成一块，避免重叠刚体互相挤飞。
    pub(super) fn admit(&mut self, at: Vec3) -> bool {
        if !self.checked {
            self.checked = true;
            if std::env::var("MW_DEBRIS_GPU").as_deref() == Ok("1") {
                let limit = std::env::var("MW_DEBRIS_LIMIT")
                    .ok()
                    .and_then(|v| v.parse::<u32>().ok())
                    .unwrap_or(MOST as u32)
                    .clamp(MOST as u32, MAX_BODIES);
                match Scene::installed(limit) {
                    Ok(scene) => {
                        eprintln!("已启用碎块计算预览，上限 {limit}");
                        self.active = Some(Active {
                            scene,
                            limit: limit as usize,
                            bodies: Vec::new(),
                            boxes: Vec::new(),
                            visited: HashSet::new(),
                            births: HashSet::new(),
                            peak: 0,
                        });
                    }
                    Err(why) => eprintln!("使用普通碎块效果：{why}"),
                }
            }
        }
        self.active
            .as_mut()
            .is_none_or(|s| s.births.insert(mw_player::cell_at((at * 2.).as_dvec3())))
    }

    pub(super) fn advance(
        &mut self,
        dt: f32,
        base: CellVec,
        chips: &mut [Chip],
        solid: &dyn Fn(CellVec) -> bool,
    ) -> bool {
        let Some(active) = &mut self.active else {
            return false;
        };
        active.births.clear();
        active.peak = active.peak.max(chips.len());
        // 长帧只推进有限的视觉时间，防止为了追帧反复等待设备。
        match active.advance(dt.min(0.05), base, chips, solid) {
            Ok(()) => true,
            Err(why) => {
                eprintln!("切回普通碎块效果：{why}");
                self.active = None;
                false
            }
        }
    }

    pub(super) fn clear(&mut self) {
        // 最后一块消失后撤下碰撞体，保留计算上下文供下一次爆炸使用。
        if let Some(active) = &mut self.active {
            eprintln!("本轮活动碎块峰值 {}", active.peak);
            active.peak = 0;
            if let Err(why) = active.scene.step(1. / 120., &mut [], &[]) {
                eprintln!("清空碎块场景失败：{why}");
                self.active = None;
            }
        }
    }
}

impl Active {
    fn advance(
        &mut self,
        dt: f32,
        base: CellVec,
        chips: &mut [Chip],
        solid: &dyn Fn(CellVec) -> bool,
    ) -> Result<(), String> {
        self.bodies.clear();
        self.boxes.clear();
        self.visited.clear();
        for c in chips.iter() {
            self.bodies.push(Body {
                id: c.id,
                center: c.at.to_array(),
                half: c.half,
                rotation: c.turn.to_array(),
                velocity: c.vel.to_array(),
                spin: c.spin.to_array(),
            });
            terrain(c, dt, base, solid, &mut self.visited, &mut self.boxes)?;
        }
        self.scene.step(dt, &mut self.bodies, &self.boxes)?;
        for (c, body) in chips.iter_mut().zip(&self.bodies) {
            c.at = Vec3::from_array(body.center);
            c.vel = Vec3::from_array(body.velocity);
            c.turn = Quat::from_array(body.rotation).normalize();
            c.spin = Vec3::from_array(body.spin);
        }
        Ok(())
    }
}

// 每帧重查扫过的格子。用外接球覆盖旋转，给重力下落与接触留出余量。
// 不扫描相距很远的两处爆炸之间的空地，更不为装饰碎块加载区块。
fn terrain(
    c: &Chip,
    dt: f32,
    base: CellVec,
    solid: &dyn Fn(CellVec) -> bool,
    visited: &mut HashSet<CellVec>,
    boxes: &mut Vec<Collider>,
) -> Result<(), &'static str> {
    let end = c.at + c.vel * dt;
    let margin = Vec3::splat(c.half * 3_f32.sqrt() + 0.1);
    let lo = mw_player::cell_at((c.at.min(end) - margin).as_dvec3());
    let hi = mw_player::cell_at((c.at.max(end) + margin).as_dvec3());
    if !end.is_finite() || end.abs().max_element() > 65536. || (hi - lo).max_element() > 16 {
        return Err("碎块超过局部碰撞范围");
    }
    for z in lo.z..=hi.z {
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let cell = CellVec::new(x, y, z);
                if !visited.insert(cell) {
                    continue;
                }
                if visited.len() > 4 * MAX_BOXES {
                    return Err("碎块地形采样超出预算");
                }
                if solid(base.saturating_add(cell)) {
                    if boxes.len() == MAX_BOXES {
                        return Err("碎块碰撞盒超出预算");
                    }
                    boxes.push(Collider {
                        center: (cell.as_vec3() + 0.5).to_array(),
                        half: [0.5; 3],
                    });
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blast_view::chips::Chips;
    use mw_world::Coord;

    fn sample(id: u32) -> Chip {
        Chip {
            id,
            at: Vec3::splat(0.5),
            vel: Vec3::X * 60.,
            half: 0.15,
            turn: Quat::IDENTITY,
            spin: Vec3::ZERO,
            tiles: [1; 6],
            age: 0.,
            life: 1.,
        }
    }

    #[test]
    fn swept_boxes_are_local_unique_and_observe_removals() {
        let far: Coord = 1 << 40;
        let base = CellVec::new(-far, 0, far);
        let wall = base + CellVec::X;
        let solid = |pos| pos == wall;
        let mut visited = HashSet::new();
        let mut boxes = Vec::new();
        // 一步横穿三格，墙在起点和终点之间。两块扫过同一格只交一个盒子。
        for id in [1, 2] {
            terrain(&sample(id), 0.05, base, &solid, &mut visited, &mut boxes).unwrap();
        }
        assert_eq!(boxes.len(), 1);
        assert_eq!(boxes[0].center, [1.5, 0.5, 0.5]);
        visited.clear();
        boxes.clear();
        terrain(&sample(1), 0.05, base, &|_| false, &mut visited, &mut boxes).unwrap();
        assert!(boxes.is_empty());
    }

    #[cfg(feature = "factory")]
    #[test]
    fn turning_particles_off_clears_the_live_mesh() {
        use crate::blast_view::{BlastView, Shared, LINK};
        use mw_ui::settings::{ParticleDensity, Settings};

        let game = crate::test_game::blank(&Default::default());
        let mut view = BlastView {
            active: true,
            ..BlastView::default()
        };
        view.chips.all.push(sample(1));
        assert!(!view.meshes(&game).is_empty());
        let settings = Settings {
            particles: ParticleDensity::Off,
            ..Settings::default()
        };
        LINK.set(Some(Ok(Shared::default())));
        view.update(&game, &[], &settings, glam::DVec3::ZERO, Vec3::X, 0.01);
        LINK.set(None);
        assert!(!view.active());
        assert!(view.meshes(&game).is_empty());
    }

    #[test]
    fn fallback_limits_work_and_ages_once() {
        let mut chips = Chips {
            all: (1..=MAX_BODIES).map(sample).collect(),
            ..Chips::default()
        };
        chips.step(0.025, &|_| false);
        assert_eq!(chips.all.len(), MOST);
        assert!(chips.all.iter().all(|c| c.age == 0.025));
        assert!((1.9..2.1).contains(&chips.all[0].at.x));
    }
}
