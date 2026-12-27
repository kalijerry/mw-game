//! 束线上的部件，以及束流走完之后的样子。

/// 一次聚焦管得住几段：再往后每一段都要丢束。
pub const FOCUS_SPAN: u32 = 4;
/// 每个加速腔走一次加的能量（兆电子伏）。
pub const CAVITY_MEV: u32 = 10;
/// 储存环里束流绕几圈后引出。
pub const RING_TURNS: u32 = 8;
/// 环至少要这么多块弯转磁铁才转得回来。
pub const MIN_BENDS: usize = 4;

/// 失焦时每段丢掉的千分比。
const DRIFT_LOSS: u32 = 80;
/// 两块聚焦磁铁紧挨着，聚过了头丢掉的千分比。
const OVERFOCUS_LOSS: u32 = 50;

/// 束里的粒子。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Particle {
    /// 质子：打靶、注入。
    Proton,
    /// 电子：在环里出同步光。
    Electron,
}

/// 束线上的一段，按一格算。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// 空的真空管道。
    Pipe,
    /// 加速腔。
    Cavity,
    /// 聚焦磁铁。
    Quad,
    /// 弯转磁铁；档位越高，同样长的直边能扛的能量越高。只能放在环里。
    Bend(u8),
}

/// 走到终端的束。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beam {
    /// 粒子种类。
    pub particle: Particle,
    /// 能量（兆电子伏）。
    pub energy: u32,
    /// 还剩几成束，千分比。
    pub intensity: u32,
    /// 是不是经过储存环引出的。
    pub from_ring: bool,
}

impl Beam {
    /// 引出以后再走一段直线到终端：引出处算聚焦过一次，之后照样按间距丢束。
    pub fn carry(mut self, pieces: &[Piece]) -> Beam {
        self.intensity = focus(pieces, &mut 0, self.intensity);
        self
    }
}

/// 束线接不通的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// 直线段里放了弯转磁铁。
    BendOutsideRing,
    /// 环里弯转磁铁不够，束转不回来。
    RingOpen,
    /// 注入的能量已经超过环的磁铁扛得住的上限，束撞在管壁上。
    TooStiff {
        /// 这个环的能量上限。
        limit: u32,
    },
}

/// 沿一段部件走一遍后还剩几成束。`since` 是上一次聚焦以来的段数，接着往下传。
fn focus(pieces: &[Piece], since: &mut u32, mut intensity: u32) -> u32 {
    let mut previous = None;
    for &piece in pieces {
        let lost = if piece == Piece::Quad {
            *since = 0;
            if previous == Some(Piece::Quad) {
                OVERFOCUS_LOSS
            } else {
                0
            }
        } else {
            *since += 1;
            if *since > FOCUS_SPAN {
                DRIFT_LOSS
            } else {
                0
            }
        };
        intensity = intensity * (1000 - lost) / 1000;
        previous = Some(piece);
    }
    intensity
}

fn cavities(pieces: &[Piece]) -> u32 {
    pieces.iter().filter(|&&p| p == Piece::Cavity).count() as u32
}

/// 环的能量上限：最弱的弯转磁铁乘以最短的直边（两块弯转磁铁之间的段数，至少算一段）。
/// 直边越长、磁铁越强，能扛的能量越高。
fn limit(ring: &[Piece]) -> Result<u32, Fault> {
    let bends: Vec<(usize, u8)> = ring
        .iter()
        .enumerate()
        .filter_map(|(i, p)| match p {
            Piece::Bend(tier) => Some((i, *tier)),
            _ => None,
        })
        .collect();
    if bends.len() < MIN_BENDS {
        return Err(Fault::RingOpen);
    }
    let weakest = bends.iter().map(|b| b.1).min().unwrap_or(1);
    let per_piece = if weakest >= 2 { 120 } else { 40 };
    let shortest = bends
        .iter()
        .zip(bends.iter().cycle().skip(1))
        .map(|(a, b)| (b.0 + ring.len() - a.0 - 1) % ring.len())
        .min()
        .unwrap_or(0);
    Ok(per_piece * (shortest.max(1) as u32))
}

/// 走完直线注入段和储存环。环里按绕一圈算一次束损（匹配好坏在第一圈就定了），
/// 能量按加速腔数乘圈数往上加，到环的上限为止。
pub fn transport(
    particle: Particle,
    injector: &[Piece],
    ring: Option<&[Piece]>,
) -> Result<Beam, Fault> {
    if injector.iter().any(|p| matches!(p, Piece::Bend(_))) {
        return Err(Fault::BendOutsideRing);
    }
    let mut since = 0;
    let mut intensity = focus(injector, &mut since, 1000);
    let mut energy = cavities(injector) * CAVITY_MEV;
    if let Some(ring) = ring {
        let limit = limit(ring)?;
        if energy > limit {
            return Err(Fault::TooStiff { limit });
        }
        intensity = focus(ring, &mut since, intensity);
        energy = (energy + cavities(ring) * CAVITY_MEV * RING_TURNS).min(limit);
    }
    Ok(Beam {
        particle,
        energy,
        intensity,
        from_ring: ring.is_some(),
    })
}
