//! 缆绳：分段试验，从轨道往下放，接到地面锚点后能加股、换段。

/// 一股在满品质下能吊的公斤数（暂定）。
pub const STRAND_KG: u32 = 20_000;
/// 试验载荷相对设计载重的千分比：试到设计值的一倍又四分之一。
pub const PROOF_PERMILLE: u32 = 1_250;

/// 锚点位置。越高缆越省，货场越难运。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// 海上平台：缆最长，接港口，吞吐最大。
    Sea,
    /// 平原货场：居中。
    Plain,
    /// 山顶：省缆，地面运输慢。
    Mountain,
}

impl Anchor {
    /// 从锚点到轨道要多少段缆。
    pub fn segments(self) -> u32 {
        match self {
            Anchor::Sea => 40,
            Anchor::Plain => 38,
            Anchor::Mountain => 32,
        }
    }

    /// 地面货场一小时能装卸多少公斤。
    pub fn yard_kg_per_hour(self) -> u32 {
        match self {
            Anchor::Sea => 120_000,
            Anchor::Plain => 80_000,
            Anchor::Mountain => 30_000,
        }
    }
}

/// 一段缆：几股长丝，编缆工序给出的品质。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment {
    /// 股数。
    pub strands: u8,
    /// 编缆品质，千分比。
    pub quality: u16,
}

impl Segment {
    /// 能吊多少公斤。
    pub fn strength_kg(self) -> u32 {
        let full = u64::from(self.strands) * u64::from(STRAND_KG);
        (full * u64::from(self.quality.min(1_000)) / 1_000) as u32
    }

    /// 按设计载重做拉力试验。过不过只看股数和品质，没有随机。
    pub fn passes(self, design_kg: u32) -> bool {
        u64::from(self.strength_kg()) * 1_000 >= u64::from(design_kg) * u64::from(PROOF_PERMILLE)
    }
}

/// 缆绳操作失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CableError {
    /// 拉力试验不过，这一段退回切短做复合材料。
    FailedProof,
    /// 已经接到锚点，不能再往下放。
    AlreadyAnchored,
    /// 没有这一段。
    NoSegment,
}

/// 一根缆。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cable {
    anchor: Anchor,
    design_kg: u32,
    /// 下标 0 是最先放下、此刻最低的一段，接地后就是地面那段。
    segments: Vec<Segment>,
}

impl Cable {
    /// 按设计载重开一根还没放下任何一段的缆。
    pub fn new(anchor: Anchor, design_kg: u32) -> Cable {
        Cable {
            anchor,
            design_kg,
            segments: Vec::new(),
        }
    }

    /// 锚点。
    pub fn anchor(&self) -> Anchor {
        self.anchor
    }

    /// 已经放下几段。
    pub fn lowered(&self) -> u32 {
        self.segments.len() as u32
    }

    /// 是否接到了地面。
    pub fn anchored(&self) -> bool {
        self.lowered() == self.anchor.segments()
    }

    /// 从轨道再放一段。先过拉力试验。
    pub fn lower(&mut self, segment: Segment) -> Result<(), CableError> {
        if self.anchored() {
            return Err(CableError::AlreadyAnchored);
        }
        if !segment.passes(self.design_kg) {
            return Err(CableError::FailedProof);
        }
        self.segments.insert(0, segment);
        Ok(())
    }

    /// 给一段加一股。
    pub fn thicken(&mut self, at: u32) -> Result<(), CableError> {
        let s = self
            .segments
            .get_mut(at as usize)
            .ok_or(CableError::NoSegment)?;
        s.strands = s.strands.saturating_add(1);
        Ok(())
    }

    /// 换掉一段，返回退役的旧段。新段同样要过试验。
    pub fn replace(&mut self, at: u32, new: Segment) -> Result<Segment, CableError> {
        if !new.passes(self.design_kg) {
            return Err(CableError::FailedProof);
        }
        let s = self
            .segments
            .get_mut(at as usize)
            .ok_or(CableError::NoSegment)?;
        Ok(std::mem::replace(s, new))
    }

    /// 整根缆能吊的公斤数：最弱的一段。没放完为零。
    pub fn capacity_kg(&self) -> u32 {
        if !self.anchored() {
            return 0;
        }
        self.segments
            .iter()
            .map(|s| s.strength_kg())
            .min()
            .unwrap_or(0)
    }
}
