//! 萃取线上每道工序至少要接几级混合澄清槽。
//!
//! 工序写在 `data/extraction_chem.json`，这里给每道工序配一组“最难分开的两种元素”和萃取剂，
//! 级数按 [`mw_extraction::split`] 算：取能同时达到纯度和收率要求的最短那套。
//! 宿主拿结果停住接得不够长的萃取线。数值暂定。

use crate::content_shell::EXTRACTION_CHEM_JSON;
use crate::data::Tier1;
use crate::ContentError;
use mw_extraction::{purity_ppm, split, Affinity, Cascade, Extractant, MAX_STAGES};

/// 常规工序：出料里要的那种元素至少这么纯（百万分数），进料里的至少收回这么多（每千份料）。
const USUAL: (u32, u64) = (980_000, 900);
/// 试算时每种元素进多少。
const FEED: u64 = 1_000_000;
/// 料液酸度和洗液酸度，毫摩尔每升。
const ACID_MM: u32 = 1_000;
const SCRUB_MM: u32 = 1_100;

/// 一道工序最难的那一刀。
struct Cut {
    recipe: &'static str,
    /// 要进有机相的和要留在水相的。
    pair: [(&'static str, u32); 2],
    /// 纯度和收率要求。
    want: (u32, u64),
}

/// 锆和铪几乎一样，是最长的一刀。
const ZR_HF: [(&str, u32); 2] = [("hafnium", 1_300), ("zirconium", 100)];

/// 亲和力是游戏里的取值：两种元素越接近，要的级数越多。
const CUTS: [Cut; 6] = [
    Cut {
        recipe: "stage_samarium",
        pair: [("samarium", 8_000), ("cerium", 100)],
        want: USUAL,
    },
    Cut {
        recipe: "stage_platinum",
        pair: [("iridium", 2_200), ("rhodium", 100)],
        want: USUAL,
    },
    Cut {
        recipe: "stage_light",
        pair: [("neodymium", 1_600), ("praseodymium", 120)],
        want: USUAL,
    },
    Cut {
        recipe: "stage_heavy",
        pair: [("dysprosium", 1_380), ("yttrium", 100)],
        want: USUAL,
    },
    // 短线粗分，收得少；接长了同样的料收得多。
    Cut {
        recipe: "stage_zirconium_coarse",
        pair: ZR_HF,
        want: (900_000, 700),
    },
    Cut {
        recipe: "stage_zirconium",
        pair: ZR_HF,
        want: (980_000, 900),
    },
];

/// 接 `stages` 级时（三分之二萃取、三分之一洗涤）这一刀够不够。
fn enough(pair: [(&str, u32); 2], want: (u32, u64), stages: u16) -> bool {
    let affinities = pair.map(|(element, d_milli)| Affinity { element, d_milli });
    let extractant = Extractant {
        reference_acid_mm: ACID_MM,
        acid_order: 3,
        loss_ul_per_l: 0,
        affinities: &affinities,
    };
    let extraction = (stages * 2).div_ceil(3);
    let cascade = Cascade {
        extraction_stages: extraction,
        scrub_stages: stages - extraction,
        phase_ratio_milli: 1_000,
        feed_acid_mm: ACID_MM,
        scrub_acid_mm: SCRUB_MM,
    };
    let feed = [(pair[0].0, FEED), (pair[1].0, FEED)];
    let Ok(out) = split(&extractant, &cascade, &feed) else {
        return false;
    };
    purity_ppm(&out.extract, pair[0].0) >= want.0 && out.extract[0].1 >= FEED / 1_000 * want.1
}

/// 一道工序的出料物品和它要的级数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageNeed {
    /// 工序键。
    pub recipe: String,
    /// 出料物品键（不带 `base:`）。宿主按物品和流体出料一起认工序。
    pub outputs: Vec<String>,
    /// 流体出料键和每批的量。
    pub fluids: Vec<(String, u32)>,
    /// 至少几级。
    pub stages: u16,
}

/// 全部萃取工序要的级数。
pub fn stage_needs() -> Result<Vec<StageNeed>, ContentError> {
    let data: Tier1 =
        serde_json::from_str(EXTRACTION_CHEM_JSON).map_err(|e| ContentError(e.to_string()))?;
    let need = |key: &str| {
        let cut = CUTS.iter().find(|c| c.recipe == key)?;
        (2..=MAX_STAGES).find(|&n| enough(cut.pair, cut.want, n))
    };
    data.fluid_recipes
        .iter()
        .map(|r| {
            let stages = need(&r.key)
                .ok_or_else(|| ContentError(format!("no stage count for {}", r.key)))?;
            Ok(StageNeed {
                recipe: r.key.clone(),
                outputs: r.item_outputs.iter().map(|o| o.0.clone()).collect(),
                fluids: r.outputs.iter().map(|o| (o.0.clone(), o.1)).collect(),
                stages,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::stage_needs;

    /// 相邻两种元素越接近，线越长。
    #[test]
    fn closer_elements_need_longer_lines() {
        let needs = stage_needs().unwrap();
        let got: Vec<(&str, u16)> = needs
            .iter()
            .map(|n| (n.recipe.as_str(), n.stages))
            .collect();
        assert_eq!(
            got,
            [
                ("stage_samarium", 6),
                ("stage_platinum", 12),
                ("stage_light", 18),
                ("stage_heavy", 24),
                ("stage_zirconium_coarse", 10),
                ("stage_zirconium", 33)
            ]
        );
    }
}
