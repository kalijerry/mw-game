//! 从 `plant` 拆出：`weed`、`cast`、`light_beside` 等。

use super::*;

impl Bot {
    /// 自己站在草丛里时，草会挡住朝下的准星，先拔掉。
    pub(super) fn weed(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let point = mid(at) - Vec3::Y * 0.52;
        for _ in 0..4 {
            let dir = (point - self.eye()).normalize_or_zero();
            let Some([x, y, z]) = self.game.pick_far(self.eye(), dir, 5.0) else {
                return Ok(());
            };
            let hit = BlockPos::new(x, y, z);
            if self.is_solid(hit) || self.mine.contains(&[x, y, z]) {
                return Ok(());
            }
            self.break_cell(hit)?;
        }
        Ok(())
    }

    /// 砂床浇一炉第 `layout` 套铸件，旁边要有篝火。
    pub(crate) fn cast(&mut self, layout: usize, depth: u32) -> Result<(), Stuck> {
        let bed = self.station("casting_bed", depth)?;
        let ring = (-1..=1).flat_map(|x| (-1..=1).map(move |z| [x, 0, z]));
        let spots: Vec<BlockPos> = ring.map(|d| bed.offset(d)).collect();
        if !spots.iter().any(|p| self.name(*p).contains("campfire")) {
            self.obtain("campfire", 1, depth + 1)?;
            if !self.light_beside(bed, &spots)? {
                // 拆下来，下次换个地方摆。
                self.uproot(bed, "casting_bed")?;
                let from = self.feet();
                let far = move |_: &Bot, p| mid(p).distance(from) > 6.0;
                self.go(from + Vec3::X * 9.0, &far)?;
                return match depth < 20 {
                    true => self.cast(layout, depth + 10),
                    false => Err("砂床旁边摆不下篝火".into()),
                };
            }
        }
        let seen = self.beds_seen();
        self.open(bed, |_| true)?;
        self.game
            .take_casting_request()
            .ok_or("右键砂床没有打开窗口")?;
        self.await_bed(seen);
        self.carve(bed, layout)?;
        let poured = self.with_survival(|g, s| g.pour_casting(bed, s));
        self.diary.all.clicks += 1;
        self.wait(3.0);
        match poured {
            Ok(p) if p.done() => Ok(()),
            Ok(p) => Err(format!("没铸成：灌到 {:?}，成色 {:?}", p.filled, p.alloy)),
            Err(e) => Err(format!("开不了炉：{e:?}")),
        }
    }

    /// 在砂床边上摆篝火：先挑空着的格，都不行就挖开一格或垫平一格再摆。
    pub(super) fn light_beside(
        &mut self,
        bed: BlockPos,
        spots: &[BlockPos],
    ) -> Result<bool, Stuck> {
        for dig in [false, true] {
            for p in spots.iter().copied().filter(|p| *p != bed) {
                self.face(bed)?;
                if self.mine.contains(&[p.x, p.y, p.z]) || self.cell() == p {
                    continue;
                }
                if dig && self.is_solid(p) && self.break_cell(p).is_err() {
                    continue;
                }
                let under = p.offset([0, -1, 0]);
                if dig && !self.is_solid(under) {
                    let Ok(block) = self.filler() else { continue };
                    if self.place_at(block, under).is_err() {
                        continue;
                    }
                }
                if !self.is_solid(p) && self.place_at("campfire", p).is_ok() {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// 挖槽：学会了就照手艺簿，没学会按铸模现找一套短槽。
    pub(super) fn carve(&mut self, bed: BlockPos, layout: usize) -> Result<(), Stuck> {
        self.game.edit_casting(bed, CastingEdit::Layout(layout));
        self.game
            .edit_casting(bed, CastingEdit::Tin(good_tin(layout)));
        self.diary.all.clicks += 1 + u64::from(good_tin(layout));
        if self.game.casting_learned(layout) {
            self.game.edit_casting(bed, CastingEdit::Recall);
            self.diary.all.clicks += 1;
            self.wait(0.5);
            return Ok(());
        }
        let cells = crate::mold::channels(layout).ok_or("想不出能灌满的槽")?;
        for c in cells {
            self.game.edit_casting(bed, CastingEdit::Dig(c, true));
            self.diary.all.clicks += 1;
            self.wait(0.15);
        }
        Ok(())
    }
}
