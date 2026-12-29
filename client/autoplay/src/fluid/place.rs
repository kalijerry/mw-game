//! 照版面（[`super::layout`]）在世界里搭线和拆线：找地方、挖水坑、按先后摆、拆回背包。

use super::layout::{is_big, Layout, Piece};
use super::SHORE_PUMP;
use crate::bot::{Bot, Stuck};
use mw_play::sorter_api::cover::{cover_item, CoverWant};
use mw_world::BlockPos;

/// 找空地时离脚下最远几格。
const REACH: i32 = 12;
/// 支线从北面进主线机器：两头贴泵件的面号，和主线机器要进的第二个进料罐。
const NORTH_FACE: u8 = 5;
const SOUTH_FACE: u8 = 4;
const SECOND_TANK: u8 = 2;
const UP_FACE: u8 = 2;

impl Bot {
    /// 找地方把整条线摆下，返回西头机器的位置。
    pub(super) fn lay(&mut self, plan: &Layout, wet: bool) -> Result<BlockPos, Stuck> {
        let origin = if wet && !plan.links.is_empty() {
            // 两排各有水泵：按各自的位置找水脉。
            let pumps = plan.pieces.iter().filter(|p| p.0.starts_with("water_pump"));
            let wells: Vec<_> = pumps.map(|p| [p.1[0] + 2, p.1[2] + 4]).collect();
            self.go_to_wells(&wells, self.seed)?;
            self.cell().offset([2, 0, 4])
        } else if wet {
            // 水泵要装在地下水脉上：走过去，就在身边开线。
            self.go_to_wells(&[[2, 2]], self.seed)?;
            self.cell().offset([2, 0, 2])
        } else {
            self.flat_spot(plan)?
        };
        let cells: Vec<BlockPos> = plan.cells().map(|d| origin.offset(d)).collect();
        self.level(&cells)?;
        // 坑趁地上还空着先挖好，水临到摆取水机才倒：早倒的话，走路时会被随手垫上。
        for (_, d) in plan.pieces.iter().filter(|p| p.0 == SHORE_PUMP) {
            let pit = origin.offset(*d).offset([0, -1, 0]);
            self.dig_pit(pit).map_err(|e| format!("挖水坑：{e}"))?;
        }
        for (i, (item, d)) in plan.pieces.iter().enumerate() {
            let at = origin.offset(*d);
            let big = plan.homes.contains(d) && self.footprint(item).len() > 1;
            let pit = match item == SHORE_PUMP {
                true => self.water_pit(at.offset([0, -1, 0])),
                false => Ok(()),
            };
            // 倒完水先原地摆：一走动，水坑就可能被当成路垫上。
            // 接支线的管排在最后，一条支线一节。
            let first_link = plan.pieces.len() - plan.links.len();
            let link = i.checked_sub(first_link).map(|n| plan.links[n]);
            let done = pit.and_then(|()| match big {
                _ if is_big(item) => self.place_link(item, at, [0, 0, d[2].signum()]),
                _ if link.is_some() => {
                    let outlet = link.map_or(1, |l| l.outlet);
                    let target = at.offset([0, 0, 1]);
                    let inlet = self.pump_cover(target, NORTH_FACE, true, SECOND_TANK);
                    let out = inlet.and_then(|()| match outlet {
                        1 => Ok(()),
                        n => self.pump_cover(at.offset([0, 0, -1]), SOUTH_FACE, false, n),
                    });
                    out.and_then(|()| self.place_firmly(item, at))
                }
                true => self.place_facing_north(item, at),
                // 立管和火炬悬在机器顶上，贴着下面那件点上去。
                false if d[1] > 0 => self.vent_piece(plan, item, at, *d),
                false if item == SHORE_PUMP => self.place_on_water(item, at),
                false if plan.taps.iter().any(|t| t.0 == *d) => self
                    .side_tap(plan, at, *d)
                    .and_then(|()| self.place_from_south(item, at)),
                false if plan.boosted => self.place_firmly(item, at),
                false => self.place_from_south(item, at),
            });
            if done.is_ok() && (big || is_big(item)) {
                // 只记这一件占的格：还没摆的整件先记上，走路会绕开，站位就没了。
                let cells = match is_big(item) {
                    true => self.link_cells(item, [0, 0, d[2].signum()]),
                    false => self.footprint(item),
                };
                for c in cells.into_iter().skip(1) {
                    let p = at.offset(c);
                    self.mine.insert([p.x, p.y, p.z]);
                }
            }
            if let Err(e) = done {
                self.claim(origin, plan, false);
                self.tear_down(origin, &plan.pieces[..i])?;
                return Err(format!("搭流体线摆 {item}：{e}"));
            }
        }
        Ok(origin)
    }

    /// 摆机器顶上的立管和贴着它的火炬，都要蹲着：对着机器右键是开窗口。
    /// 火炬先摆，立管那格临时垫一块当支撑；管要抽的不是第一个罐时，先在机器顶面贴泵件。
    fn vent_piece(
        &mut self,
        plan: &Layout,
        item: &str,
        at: BlockPos,
        d: [i32; 3],
    ) -> Result<(), Stuck> {
        self.sneaking = true;
        let done = if item == super::vent::FLARE {
            // 立管在朝机器这一排的那一侧。
            let filler = self.filler();
            let pipe = plan.vents.iter().find(|v| v.0[0] == d[0] && v.0[1] == d[1]);
            let pipe = pipe.filter(|v| (v.0[2] - d[2]).abs() == 1);
            filler.and_then(|f| {
                let z = pipe.ok_or("火炬旁边没有立管")?.0[2] - d[2];
                let under = at.offset([0, 0, z]);
                self.place_firmly(f, under)?;
                let done = self.place_firmly(item, at);
                self.sneaking = false;
                self.break_cell(under)?;
                done
            })
        } else {
            let under = at.offset([0, -1, 0]);
            let outlet = plan.vents.iter().find(|v| v.0 == d && v.1 > 1);
            let cover = outlet.map_or(Ok(()), |v| self.pump_cover(under, UP_FACE, false, v.1));
            cover.and_then(|()| self.place_firmly(item, at))
        };
        self.sneaking = false;
        done
    }

    /// 流体管默认走第一个罐：在接管面贴泵件，把这根管指到第 `outlet` 个进料罐或输出罐。
    pub(super) fn pump_cover(
        &mut self,
        machine: BlockPos,
        face: u8,
        pull: bool,
        outlet: u8,
    ) -> Result<(), Stuck> {
        let want = CoverWant::PumpAt {
            pull,
            tier: 0,
            outlet,
        };
        self.face(machine)?;
        self.configure(machine, &cover_item(face, Some(&want)))
    }

    /// 整机主格以外的格也记成自己的：走路和清理时不许挖，挖掉一格整件就没了。
    pub(super) fn claim(&mut self, origin: BlockPos, plan: &Layout, mine: bool) {
        for d in &plan.bulk {
            let p = origin.offset(*d);
            match mine {
                true => self.mine.insert([p.x, p.y, p.z]),
                false => self.mine.remove(&[p.x, p.y, p.z]),
            };
        }
    }

    /// 站到北面摆整机，让它正面朝北，占的格子才和版面对得上。
    fn place_facing_north(&mut self, item: &str, at: BlockPos) -> Result<(), Stuck> {
        self.go_north(at)?;
        self.place_at(item, at)?;
        // 放不下的整机，服务端回话后会撤掉。
        self.wait(1.0);
        let name = self.name(at);
        let id = self.id(item)?;
        let block = self.bindings().block_of(id);
        match self.game.block(at) == block {
            true => Ok(()),
            false => Err(format!("{item} 没按朝北摆下，现在是 {name}")),
        }
    }

    /// 在水坑上摆取水机。不走动就点得上最好；点不上就在旁边临时垫一块来点，摆完挖掉。
    fn place_on_water(&mut self, item: &str, at: BlockPos) -> Result<(), Stuck> {
        if self.place_at(item, at).is_ok() {
            return Ok(());
        }
        let beside = crate::power::FLAT.map(|d| at.offset(d));
        let free = |p: &BlockPos| {
            let floor = self.is_solid(p.offset([0, -1, 0]));
            floor && !self.is_solid(*p) && !self.wet(*p)
        };
        let prop = beside.into_iter().find(free).ok_or("取水机旁边没处垫")?;
        let filler = self.filler()?;
        self.place_firmly(filler, prop)?;
        let done = self.place_at(item, at);
        self.break_cell(prop)?;
        done
    }

    fn go_south(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let goal = crate::path::mid(at.offset([0, 0, 2]));
        self.go(goal, &move |_, p| {
            (p.x - at.x).abs() <= 1 && (at.z + 1..=at.z + 2).contains(&p.z)
        })
    }

    /// 机器后面的件从南面摆：站在里侧摆，容易把自己圈在机器和传动中间。
    fn place_from_south(&mut self, item: &str, at: BlockPos) -> Result<(), Stuck> {
        let south = self.go_south(at);
        match south.and_then(|()| self.place_at(item, at)) {
            Ok(()) => Ok(()),
            Err(_) => self.place_firmly(item, at),
        }
    }

    pub(super) fn go_north(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let goal = crate::path::mid(at.offset([0, 0, -3]));
        self.go(goal, &move |_, p| {
            // 不许比机器低：不限高度时会原地挖下去一格，后面那排件脚下就空了。
            p.x == at.x && p.y >= at.y && (at.z - 3..=at.z - 2).contains(&p.z)
        })
    }

    /// 身边一块地面齐整、没有水且与己方已有方块至少隔一格水平空隙的地方。
    fn flat_spot(&mut self, plan: &Layout) -> Result<BlockPos, Stuck> {
        let me = self.cell();
        let near = (-REACH..=REACH).flat_map(|x| (-REACH..=REACH).map(move |z| (x, z)));
        let mut near: Vec<_> = near.collect();
        near.sort_unstable_by_key(|(x, z)| (x * x + z * z, *x, *z));
        let fits = |origin: BlockPos| {
            plan.cells().all(|d| {
                let p = origin.offset(d);
                let ours = !super::spacing::clear_of_mine(&self.mine, p);
                let floor = d[1] > 0 || self.is_solid(p.offset([0, -1, 0]));
                floor && !self.wet(p) && !ours && p != me
            })
        };
        let mut spots = near.into_iter().map(|(x, z)| me.offset([x, 0, z]));
        spots
            .find(|&o| fits(o))
            .ok_or_else(|| "附近没有平地搭流体线".to_owned())
    }

    /// 从后往前拆，收回背包。大件最后拆：挡在它们前面的先拿走才看得见。
    pub(super) fn tear_down(&mut self, origin: BlockPos, pieces: &[Piece]) -> Result<(), Stuck> {
        let small = pieces.iter().rev().filter(|p| !is_big(&p.0));
        let big = pieces.iter().rev().filter(|p| is_big(&p.0));
        // 火炬先拆：它压着的那节细管才瞄得到。
        let flares = pieces.iter().filter(|p| p.0 == super::vent::FLARE);
        let small = small.filter(|p| p.0 != super::vent::FLARE);
        // 被大件围住够不着的小件，等大件拆完再拆一次。
        let mut left = Vec::new();
        for piece in flares.chain(small).chain(big) {
            if let Err(e) = self.take_down(origin, piece) {
                match is_big(&piece.0) {
                    true => return Err(e),
                    false => left.push(piece),
                }
            }
        }
        for piece in left {
            self.take_down(origin, piece)?;
        }
        // 坑里的水舀回桶里，下一条线接着用。
        for (_, d) in pieces.iter().filter(|p| p.0 == SHORE_PUMP) {
            let done = self.scoop(origin.offset(*d).offset([0, -1, 0]));
            done.map_err(|e| format!("舀回坑里的水：{e}"))?;
        }
        Ok(())
    }

    fn take_down(&mut self, origin: BlockPos, (item, d): &Piece) -> Result<(), Stuck> {
        let at = origin.offset(*d);
        // 拆邻居时顺手带掉的小件，这里已经空了。
        if !is_big(item) && self.name(at).ends_with(":air") {
            self.mine.remove(&[at.x, at.y, at.z]);
            self.placed_as.remove(&[at.x, at.y, at.z]);
            return Ok(());
        }
        let done = if is_big(item) {
            self.uproot_body(at, item, [0, 0, d[2].signum()])
        } else if self.footprint(item).len() > 1 {
            // 整机从北面拆：正面朝着这边，别的格挡不着。
            // 主格瞄不到时，整件哪一格拆掉都算数。
            let done = self.go_north(at).and_then(|()| self.uproot(at, item));
            done.or_else(|_| self.uproot_body(at, item, [0, 0, -1]))
        } else {
            // 南面那列电从南面拆：整件机器挡着北边看过来的视线。走不到就原地试。
            if d[2] > 0 {
                let _ = self.go_south(at);
            }
            self.uproot(at, item)
        };
        done.map_err(|e| format!("拆 {item} {d:?}：{e}"))
    }

    /// 变压器拆哪一格都行：主格那格不一定瞄得到，挨个试到整台没了为止。
    fn uproot_body(&mut self, at: BlockPos, item: &str, dir: [i32; 3]) -> Result<(), Stuck> {
        let mut why = Ok(());
        for c in self.link_cells(item, dir) {
            why = self.uproot(at.offset(c), item);
            if !self.is_solid(at) {
                self.mine.remove(&[at.x, at.y, at.z]);
                self.placed_as.remove(&[at.x, at.y, at.z]);
                return Ok(());
            }
        }
        why.and(Err(format!("{item} 拆不掉")))
    }
}
