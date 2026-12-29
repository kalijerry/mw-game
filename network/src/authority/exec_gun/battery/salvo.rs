//! 车队在下一物理步按船号重算射线。若首发打断了船，后续命中必须先认回原来的钢板。

use mw_fleet::Outcome;
use mw_gunnery::ShellImpact;
use mw_session::PlayerId;
use mw_space_store::{SpaceKey, Spaces};
use mw_world::{BlockPos, AIR};
use std::collections::BTreeSet;

type Hit = (SpaceKey, BlockPos, ShellImpact, PlayerId);

#[derive(Default)]
pub(in crate::authority) struct Salvo {
    step: Option<u64>,
    sent: BTreeSet<SpaceKey>,
    waiting: Vec<Hit>,
}

impl Salvo {
    /// 同一物理步同一条船只交一发；同拍的瞄准、装填指令也会调用推进，不能提前放行。
    pub(in crate::authority) fn ready(
        &mut self,
        key: SpaceKey,
        p: BlockPos,
        load: ShellImpact,
        player: PlayerId,
    ) -> bool {
        if self.sent.insert(key) {
            return true;
        }
        self.waiting.push((key, p, load, player));
        false
    }

    /// 新步先重验积压命中。不同船并行，同船按原顺序。
    pub(super) fn resume(&mut self, step: u64) -> Vec<Hit> {
        if self.step == Some(step) {
            return Vec::new();
        }
        self.step = Some(step);
        self.sent.clear();
        let mut picked = BTreeSet::new();
        let mut hits = Vec::new();
        self.waiting.retain(|hit| {
            if !picked.insert(hit.0) {
                return true;
            }
            hits.push(*hit);
            false
        });
        hits
    }

    pub(in crate::authority) fn follow(
        &mut self,
        out: &Outcome,
        spaces: &Spaces,
        descends: impl Fn(SpaceKey, SpaceKey) -> bool,
    ) {
        self.waiting.retain_mut(|(key, p, _, _)| {
            let present = |k| spaces.get(k).is_some_and(|s| s.get(*p) != AIR);
            if present(*key) {
                return true;
            }
            for &(_, new) in &out.split {
                if present(new) && descends(*key, new) {
                    *key = new;
                    return true;
                }
            }
            // 这块板已碎，不能把射线交给船上更深处的另一块板。
            false
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_gunnery::ShellKind;
    use mw_world::BlockId;

    #[test]
    fn second_round_tracks_the_plate_instead_of_shooting_through_the_original_ship() {
        let mut spaces = Spaces::new();
        let old = spaces.create(None);
        let other = spaces.create(None);
        let new = spaces.create(None);
        let p = BlockPos::new(4, 2, 1);
        let shot = ShellImpact {
            kind: ShellKind::Ap,
            ray_origin: [4.5, 2.5, 0.99],
            ray_dir: [0., 0., 1.],
            penetration: 2.4,
            impulse_mag: 70.,
            contact_duration_s: 0.01,
            blast_radius: 0.,
        };
        let mut salvo = Salvo::default();
        let player = PlayerId(1);
        assert!(salvo.resume(8).is_empty());
        assert!(salvo.ready(old, p, shot, player));
        assert!(salvo.ready(other, p, shot, player));
        assert!(!salvo.ready(old, p, shot, player));
        assert!(!salvo.ready(old, p.offset([1, 0, 0]), shot, player));
        assert!(salvo.resume(8).is_empty());
        // 母船的后排钢板、无关船只同坐标的钢板，都不能接走第二发。
        spaces
            .get_mut(old)
            .unwrap()
            .set(p.offset([0, 0, 1]), BlockId(1));
        for k in [other, new] {
            spaces.get_mut(k).unwrap().set(p, BlockId(1));
        }
        let out = Outcome {
            split: vec![(SpaceKey(40), other), (old, new)],
            ..Outcome::default()
        };
        salvo.follow(&out, &spaces, |k, child| out.split.contains(&(k, child)));
        assert_eq!(salvo.resume(9), [(new, p, shot, player)]);
        assert!(salvo.resume(10).is_empty(), "已碎的钢板应取消排队");
    }
}
