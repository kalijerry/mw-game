//! 只在编辑批次变化时重建稀疏索引。近处保留列，远处使用区块主色与峰顶。
use super::*;
use mw_horizon::{orbit::Node, Field, Rings, CELL, SIZE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Peak {
    top: Coord,
    color: [u8; 3],
    at: [Coord; 2],
}

#[derive(Default)]
pub(in crate::far_view) struct Snapshot {
    columns: BTreeMap<[Coord; 2], Peak>,
    chunks: BTreeMap<[Coord; 2], Peak>,
    sea: Coord,
}

fn insert(map: &mut BTreeMap<[Coord; 2], Peak>, key: [Coord; 2], peak: Peak) {
    let p = map.entry(key).or_insert(peak);
    if peak.top > p.top {
        *p = peak;
    }
}

impl Snapshot {
    pub(super) fn new(records: &Records, sea: Coord) -> Self {
        let mut out = Self {
            sea,
            ..Self::default()
        };
        for (p, cols) in records {
            let mut colors = BTreeMap::new();
            let mut highest = None;
            for c in cols {
                let at = [
                    p.x * 16 + Coord::from(c.at % 16),
                    p.z * 16 + Coord::from(c.at / 16),
                ];
                let peak = Peak {
                    top: p.y * 16 + Coord::from(c.y) + 1,
                    color: c.color,
                    at,
                };
                *colors.entry(c.color).or_insert(0_usize) += 1;
                insert(&mut out.columns, at, peak);
                if highest.is_none_or(|v: Peak| v.top < peak.top) {
                    highest = Some(peak);
                }
            }
            if let Some(mut peak) = highest {
                if let Some((rgb, _)) = colors.into_iter().max_by_key(|(_, count)| *count) {
                    peak.color = rgb;
                }
                insert(&mut out.chunks, [p.x, p.z], peak);
            }
        }
        out
    }

    pub(in crate::far_view) fn outer(&self, rings: &mut Rings) {
        // 区块边界与三层格片的分界对齐，一列区块只需投影一次最高点。
        for peak in self.chunks.values() {
            rings.raise(peak.at, peak.top as f32, peak.color);
        }
    }

    pub(in crate::far_view) fn field(&self, field: &mut Field) {
        let step = Coord::from(CELL);
        let [x, z] = field.origin;
        let end = x.saturating_add(SIZE as Coord * step);
        for peak in self
            .columns
            .range([x, Coord::MIN]..[end, Coord::MIN])
            .map(|(_, v)| v)
        {
            let px = (peak.at[0] - x).div_euclid(step) as usize;
            let pz = peak.at[1].saturating_sub(z).div_euclid(step) as usize;
            if pz < SIZE {
                field.raise(px, pz, peak.top as f32, peak.color);
            }
        }
    }

    pub(in crate::far_view) fn paint(&self, n: Node, pixels: &mut [[u8; 4]]) {
        let step: Coord = 1 << n.level;
        let scale = if step > 16 { 16 } else { 1 };
        let map = if scale == 1 {
            &self.columns
        } else {
            &self.chunks
        };
        if map.is_empty() {
            return;
        }
        let [x, z] = n.origin;
        let start = x.saturating_sub(step).div_euclid(scale);
        let end = x.saturating_add(33 * step).div_euclid(scale);
        for (_, p) in map.range([start, Coord::MIN]..[end, Coord::MIN]) {
            let col = (p.at[0] - x).div_euclid(step) + 1;
            let row = p.at[1].saturating_sub(z).div_euclid(step).saturating_add(1);
            if !(0..34).contains(&row) {
                continue;
            }
            let texel = &mut pixels[(row * 34 + col) as usize];
            let h = p.top.saturating_sub(self.sea).min(4096);
            let code = if h > 64 {
                58 + (36 + (h - 64) * 12).isqrt()
            } else {
                h
            };
            let height = code.clamp(1, 255) as u8;
            if height >= texel[3] {
                texel[..3].copy_from_slice(&p.color);
                texel[3] = height;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coarse_peak_keeps_dominant_color_and_single_spire() {
        let at = ChunkPos { x: 0, y: 8, z: 0 };
        let col = |x, y| Column {
            at: x,
            y,
            color: [if y == 15 { 5 } else { 9 }; 3],
        };
        let map = Records::from([(at, vec![col(1, 1), col(2, 1), col(3, 15)])]);
        let snapshot = Snapshot::new(&map, 60);
        let top = snapshot.chunks[&[0, 0]];
        assert_eq!((top.top, top.color, top.at), (144, [9; 3], [3, 0]));
        let mut pixels = [[0; 4]; 34 * 34];
        let mut node = Node {
            origin: [0; 2],
            level: 6,
            first_child: 0,
        };
        snapshot.paint(node, &mut pixels);
        // 顶部比海面高 84 格，编码 58 + floor(sqrt(36 + 20 * 12))。
        assert_eq!(pixels[35], [9, 9, 9, 74]);
        assert_eq!(pixels.iter().filter(|p| p[3] != 0).count(), 1);
        node.origin = [Coord::MIN, 0];
        snapshot.paint(node, &mut pixels);
        let mut sampler = mw_horizon::RingSampler::default();
        let mut rings = sampler
            .sample([0, 0], || false, |_, _| (64., None))
            .unwrap();
        snapshot.outer(&mut rings);
        assert!(!rings.raise([0, 0], 143., [1; 3]));
        assert!(rings.raise([0, 0], 145., [1; 3]));
    }
}
