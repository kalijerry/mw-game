//! 从 `roster` 拆出：`settle`、`set_pose`、`place` 等。

use super::*;

impl World {
    /// 格子变过之后：重算质量和外形，处理断开，运动状态按质心守恒。
    ///
    /// `joined` 表示已经确认还连成一整块，不用再整辆查。
    pub(crate) fn settle(&mut self, id: CraftId, joined: bool, events: &mut Vec<Event>) {
        self.settle_edit(id, joined, None, events);
    }

    pub(super) fn settle_edit(
        &mut self,
        id: CraftId,
        joined: bool,
        single: Option<Cell3>,
        events: &mut Vec<Event>,
    ) {
        let Some(craft) = self.crafts.get(&id) else {
            return;
        };
        let pose = self.pose_of(craft);
        let b = &self.bodies[craft.body];
        let (at, turn) = (b.translation(), *b.rotation());
        if (joined || craft.grid.is_whole()) && craft.grid.is_body() {
            if let Some(craft) = self.crafts.get_mut(&id) {
                craft.refresh_edit(&self.tune, single);
            }
            self.attach(id);
            self.place(id, &pose);
            return;
        }
        // 没有实心方块的碎块（单个车轮、螺旋桨）撑不起一个刚体，当作掉落。
        let (whole, loose): (Vec<Grid>, Vec<Grid>) =
            craft.grid.split().into_iter().partition(Grid::is_body);
        for (cell, was) in loose.iter().flat_map(Grid::iter) {
            events.push(Event::CellBroken {
                craft: id,
                cell,
                was: *was,
                at: (at + turn * point(mid(cell))).into(),
            });
        }
        let mut parts = whole.into_iter();
        let Some(main) = parts.next() else {
            self.remove(id);
            events.push(Event::Gone(id));
            return;
        };
        let mut water = craft.ballast.split_water(parts.as_slice()).into_iter();
        if let Some(craft) = self.crafts.get_mut(&id) {
            craft.grid = main;
            craft.refresh(&self.tune);
        }
        self.attach(id);
        self.place(id, &pose);
        for part in parts {
            let into = self.insert(part, &pose, false);
            if let Some(hydraulics) = water.next().flatten() {
                self.recall(
                    into,
                    &crate::Memory {
                        hydraulics: Some(hydraulics),
                        ..crate::Memory::default()
                    },
                );
            }
            events.push(Event::Split { from: id, into });
        }
    }

    /// 直接摆到某个姿态：读档、传送、联机校正用。太快的速度会压到 [`crate::Tune::top_speed`]。
    ///
    /// # Errors
    ///
    /// 载具不存在，或姿态里有不正常的数。
    pub fn set_pose(&mut self, id: CraftId, pose: &Pose) -> Result<(), Refuse> {
        check_pose(pose)?;
        self.crafts
            .contains_key(&id)
            .then_some(())
            .ok_or(Refuse::Missing)?;
        self.place(id, pose);
        Ok(())
    }

    pub(super) fn place(&mut self, id: CraftId, pose: &Pose) {
        self.motion.remove(&id);
        let Some(c) = self.crafts.get_mut(&id) else {
            return;
        };
        c.slack = 0.0;
        for w in &mut c.wheels {
            w.grab = None;
        }
        let [x, y, z, w] = pose.turn.0.map(|v| v as f32);
        let b = &mut self.bodies[c.body];
        let turn = Rotation::from_xyzw(x, y, z, w).normalize();
        let spin = vector(pose.spin).clamp_length_max(self.tune.top_spin);
        // 原点速度换成质心速度。
        let v: Vector = vector(pose.velocity) + spin.cross(turn * c.center);
        b.set_translation(vector(pose.at), true);
        b.set_rotation(turn, true);
        b.set_angvel(spin, true);
        b.set_linvel(v.clamp_length_max(self.tune.top_speed), true);
    }

    /// 求解器里改碰撞体要用到的几样。
    pub(crate) fn parts(&mut self) -> (&mut crate::terrain::Terrain, Parts<'_>) {
        (
            &mut self.terrain,
            Parts {
                colliders: &mut self.colliders,
                islands: &mut self.islands,
                bodies: &mut self.bodies,
                soft: &mut self.soft,
            },
        )
    }
}
