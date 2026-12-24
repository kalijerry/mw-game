//! 从 `regions` 拆出：`last_deck_contacts`、`frame_sample`、`origin_and_center` 等。

use super::*;

impl Regions {
    pub fn last_deck_contacts(&self) -> Vec<DeckContactReport> {
        let each = |r: &Region| {
            let found = r.physics.last_deck_contacts().iter();
            let out = found.map(|c| DeckContactReport {
                point: r.outward(c.point),
                ..*c
            });
            out.collect::<Vec<_>>()
        };
        self.all.values().flat_map(each).collect()
    }

    pub fn frame_sample(&self, b: Body) -> Option<FrameSample> {
        let r = self.of(b)?;
        let s = r.physics.frame_sample(b.craft)?;
        Some(FrameSample {
            origin: r.outward(s.origin),
            ..s
        })
    }

    pub fn origin_and_center(&self, b: Body) -> Option<OriginAndCenter> {
        self.of(b)?.origin_and_center(b.craft)
    }

    pub fn reset_motion_anchor(&mut self, b: Body) {
        if let Some(r) = self.of_mut(b) {
            r.physics.reset_motion_anchor(b.craft);
        }
    }

    pub fn pose(&self, b: Body) -> Option<Pose> {
        self.of(b)?.pose(b.craft)
    }

    pub fn status(&self, b: Body) -> Option<Status> {
        self.of(b)?.physics.status(b.craft)
    }

    pub fn armor_state(&self, b: Body) -> Option<&mw_armor::ArmorState> {
        self.of(b)?.physics.armor_state(b.craft)
    }

    pub fn grid(&self, b: Body) -> Option<&Grid> {
        self.of(b)?.physics.grid(b.craft)
    }

    pub fn wheels(&self, b: Body) -> &[Wheel] {
        self.of(b).map_or(&[], |r| r.physics.wheels(b.craft))
    }

    pub fn motors(&self, b: Body) -> (&[Cell3], f32) {
        self.of(b).map_or((&[], 0.0), |r| r.physics.motors(b.craft))
    }

    pub fn current(&self, b: Body) -> f32 {
        self.of(b).map_or(0.0, |r| r.physics.current(b.craft))
    }

    pub fn energize(&mut self, b: Body, current: f32) {
        if let Some(r) = self.of_mut(b) {
            r.physics.energize(b.craft, current);
        }
    }

    pub fn memory(&self, b: Body) -> Option<Memory> {
        self.of(b)?.physics.memory(b.craft)
    }

    pub fn recall(&mut self, b: Body, memory: &Memory) {
        if let Some(r) = self.of_mut(b) {
            r.physics.recall(b.craft, memory);
        }
    }

    pub fn control(&mut self, b: Body, controls: Controls) {
        if let Some(r) = self.of_mut(b) {
            r.physics.control(b.craft, controls);
        }
    }

    pub fn remove(&mut self, b: Body) -> Option<Grid> {
        self.of_mut(b)?.physics.remove(b.craft)
    }

    pub fn edit(&mut self, b: Body, at: Cell3, cell: Option<Cell>) -> Result<Vec<Event>, Refuse> {
        let r = self.of_mut(b).ok_or(Refuse::Missing)?;
        r.physics.edit(b.craft, at, cell)
    }
}
