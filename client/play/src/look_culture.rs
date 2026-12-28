//! 基因实验室方块的准星提示：只有基因库终端右键开窗，别的方块要让玩家看出该怎么用。

use crate::look_extra::LookLine;

/// 实验室终端；窗口只从这块方块打开。
const TERMINAL: &str = "base:gene_bank_t2";
/// 贴着终端摆才起作用的部件与它管的那一步，与玩法包里的 `PART_BLOCKS` 一致。
const PARTS: [(&str, &str); 9] = [
    ("base:mutagen_chamber_t4", "play.look.culture.chamber"),
    ("base:template_writer_t4", "play.look.culture.writer"),
    ("base:growth_vat_t5", "play.look.culture.growth"),
    ("base:sampler_t2", "play.look.culture.sampler"),
    ("base:injector_t2", "play.look.culture.injector"),
    ("base:acclimator_t3", "play.look.culture.acclimator"),
    ("base:incubator_t2", "play.look.culture.incubator"),
    ("base:ferment_vat", "play.look.culture.ferment"),
    ("base:culture_vat_t3", "play.look.culture.vat"),
];

/// 方块 id 可能带朝向后缀，只看前两段。
fn hint_key(block_id: &str) -> Option<&'static str> {
    let end = block_id
        .match_indices(':')
        .nth(1)
        .map_or(block_id.len(), |(i, _)| i);
    let id = &block_id[..end];
    if id == TERMINAL {
        return Some("play.look.culture.terminal");
    }
    PARTS
        .iter()
        .find(|(block, _)| *block == id)
        .map(|&(_, key)| key)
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
            Some("play.look.culture.growth")
        );
        assert_eq!(
            hint_key("base:sampler_t2"),
            Some("play.look.culture.sampler")
        );
        assert_eq!(hint_key("base:stone"), None);
    }
}
