//! 基因实验室方块的准星提示：只有基因库终端右键开窗，别的方块要让玩家看出该怎么用。

use crate::look_extra::LookLine;

/// 实验室终端；窗口只从这块方块打开。
const TERMINAL: &str = "base:gene_bank_t2";
/// 贴着终端摆才起作用的部件，与玩法包里的 `PART_BLOCKS` 一致。
const PARTS: [&str; 3] = [
    "base:mutagen_chamber_t4",
    "base:template_writer_t4",
    "base:growth_vat_t5",
];
/// 本身不运转的实验室方块：对应的操作都在终端窗口里做。
const FOLDED: [&str; 6] = [
    "base:ferment_vat",
    "base:culture_vat_t3",
    "base:sampler_t2",
    "base:injector_t2",
    "base:acclimator_t3",
    "base:incubator_t2",
];

/// 方块 id 可能带朝向后缀，只看前两段。
fn hint_key(block_id: &str) -> Option<&'static str> {
    let end = block_id
        .match_indices(':')
        .nth(1)
        .map_or(block_id.len(), |(i, _)| i);
    let id = &block_id[..end];
    if id == TERMINAL {
        Some("play.look.culture.terminal")
    } else if PARTS.contains(&id) {
        Some("play.look.culture.part")
    } else if FOLDED.contains(&id) {
        Some("play.look.culture.folded")
    } else {
        None
    }
}

pub(crate) fn lines(block_id: &str) -> Vec<LookLine> {
    hint_key(block_id)
        .map(|k| LookLine::brief(crate::i18n::tr(k)))
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::hint_key;

    #[test]
    fn every_lab_block_has_a_hint_and_facing_is_ignored() {
        assert_eq!(
            hint_key("base:gene_bank_t2:east"),
            Some("play.look.culture.terminal")
        );
        assert_eq!(
            hint_key("base:growth_vat_t5"),
            Some("play.look.culture.part")
        );
        assert_eq!(
            hint_key("base:sampler_t2"),
            Some("play.look.culture.folded")
        );
        assert_eq!(hint_key("base:stone"), None);
    }
}
