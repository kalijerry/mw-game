//! 多级逆流萃取：料液里的几种元素按“级数、相比、酸度”分进有机相和水相。
//!
//! 用法：内容方用 [`Extractant`] 描述一种萃取剂对各元素的亲和力，用 [`Cascade`] 描述一套设备
//! 排了几级、有机相和水相的比例、料液和洗液的酸度，调 [`split`] 得到两股出料。
//! 换一种萃取剂，同一套设备就能分另一组元素。全部整数运算，只由输入决定，
//! 与帧率、线程数和推进方式无关。本包不依赖世界、物品和机器。
//!
//! 模型：某元素的分配比 `D = d_milli/1000 × (基准酸度 / 实际酸度)^酸度级数`，
//! 萃取因子 `E = D × 相比`。`N` 级逆流之后留在水相的比例是 `1 / (1 + E + … + E^N)`。
//! 洗涤段同理，用洗液酸度算出被洗回水相的部分。两股出料的量相加恒等于进料量。

mod math;

pub use math::{kept_ppm, PPM};

/// 一套设备最多排多少级（萃取段和洗涤段各自计）。
pub const MAX_STAGES: u16 = 60;

/// 萃取剂对一种元素的亲和力。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Affinity<'a> {
    pub element: &'a str,
    /// 基准酸度下的分配比，千分数。
    pub d_milli: u32,
}

/// 一种萃取剂。
#[derive(Clone, Copy, Debug)]
pub struct Extractant<'a> {
    /// `d_milli` 对应的酸度，毫摩尔每升。
    pub reference_acid_mm: u32,
    /// 分配比随酸度下降的级数；三价离子换氢离子是 3，不随酸度变是 0。
    pub acid_order: u8,
    /// 每处理一升料液损失的溶剂，微升。
    pub loss_ul_per_l: u32,
    pub affinities: &'a [Affinity<'a>],
}

/// 一套逆流设备的设置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cascade {
    pub extraction_stages: u16,
    /// 可以是 0：不洗涤，纯度低、收率高。
    pub scrub_stages: u16,
    /// 有机相与水相的体积比，千分数。
    pub phase_ratio_milli: u32,
    pub feed_acid_mm: u32,
    pub scrub_acid_mm: u32,
}

/// 设置不能开工的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// 萃取段为零，或任一段超过 [`MAX_STAGES`]。
    Stages,
    /// 相比或酸度为零。
    Zero,
    /// 料液里有萃取剂没登记的元素（给出它在料液里的下标）。
    Unknown(usize),
}

/// 一股出料：元素和量，顺序同进料。
pub type Stream<'a> = Vec<(&'a str, u64)>;

/// 分离结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Split<'a> {
    /// 进有机相、经反萃得到的一股。
    pub extract: Stream<'a>,
    /// 留在水相的萃余液。
    pub raffinate: Stream<'a>,
}

impl Cascade {
    /// 检查设置能否开工。
    pub fn check(&self) -> Result<(), Error> {
        if self.extraction_stages == 0
            || self.extraction_stages > MAX_STAGES
            || self.scrub_stages > MAX_STAGES
        {
            return Err(Error::Stages);
        }
        if self.phase_ratio_milli == 0 || self.feed_acid_mm == 0 || self.scrub_acid_mm == 0 {
            return Err(Error::Zero);
        }
        Ok(())
    }

    /// 整套设备里压着的溶剂量：每级 `stage_ml`，有机相占 `相比 / (1 + 相比)`。
    pub fn solvent_holdup_ml(&self, stage_ml: u64) -> u64 {
        let stages = u64::from(self.extraction_stages) + u64::from(self.scrub_stages);
        let ratio = u64::from(self.phase_ratio_milli);
        stages.saturating_mul(stage_ml).saturating_mul(ratio) / (1000 + ratio)
    }
}

impl Extractant<'_> {
    /// 处理 `feed_ml` 毫升料液要补多少毫升溶剂，不足一毫升按一毫升。
    pub fn solvent_loss_ml(&self, feed_ml: u64) -> u64 {
        feed_ml
            .saturating_mul(u64::from(self.loss_ul_per_l))
            .div_ceil(1_000_000)
    }

    fn d_milli(&self, element: &str) -> Option<u32> {
        let found = self.affinities.iter().find(|a| a.element == element);
        found.map(|a| a.d_milli)
    }
}

/// 把料液分成两股。`feed` 里的量单位自定（毫克、毫摩尔都行），出料用同一单位。
pub fn split<'a>(
    extractant: &Extractant<'_>,
    cascade: &Cascade,
    feed: &[(&'a str, u64)],
) -> Result<Split<'a>, Error> {
    cascade.check()?;
    let mut out = Split {
        extract: Vec::with_capacity(feed.len()),
        raffinate: Vec::with_capacity(feed.len()),
    };
    for (at, &(element, amount)) in feed.iter().enumerate() {
        let d = extractant.d_milli(element).ok_or(Error::Unknown(at))?;
        let factor = |acid| math::factor_ppm(d, extractant, acid, cascade.phase_ratio_milli);
        let loaded = PPM - kept_ppm(factor(cascade.feed_acid_mm), cascade.extraction_stages);
        // 洗涤段里被洗回水相的是“没留在有机相”的部分；不洗涤则全部留住。
        let held = match cascade.scrub_stages {
            0 => PPM,
            n => PPM - kept_ppm(factor(cascade.scrub_acid_mm), n),
        };
        let share = u128::from(loaded) * u128::from(held) / u128::from(PPM);
        let taken = (u128::from(amount) * share / u128::from(PPM)) as u64;
        out.extract.push((element, taken));
        out.raffinate.push((element, amount - taken));
    }
    Ok(out)
}

/// 一股出料里某元素占的纯度，百万分数；空料为 0。
pub fn purity_ppm(stream: &[(&str, u64)], element: &str) -> u32 {
    let total: u128 = stream.iter().map(|&(_, n)| u128::from(n)).sum();
    let mine: u128 = stream
        .iter()
        .filter(|&&(e, _)| e == element)
        .map(|&(_, n)| u128::from(n))
        .sum();
    (mine * u128::from(PPM))
        .checked_div(total)
        .map_or(0, |v| v as u32)
}
