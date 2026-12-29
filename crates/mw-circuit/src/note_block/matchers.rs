//! 方块材质到音符盒乐器音色与生物头颅叫声的映射规则。

use super::{HeadVoice, NoteInstrument, NoteVoice};

fn short_name(name: &str) -> &str {
    let no_ns = name.split_once(':').map_or(name, |(_, rest)| rest);
    no_ns.split(':').next().unwrap_or(no_ns)
}

fn has_any(tokens: &[&str], words: &[&str]) -> bool {
    tokens.iter().any(|t| words.contains(t))
}

fn copper_oxidation(body: &str, tokens: &[&str]) -> Option<u8> {
    if !tokens.contains(&"copper") || has_any(tokens, &["ore", "ingot", "campfire", "wire"]) {
        return None;
    }
    if body.starts_with("oxidized_") || body.ends_with("_oxidized") {
        Some(3)
    } else if body.starts_with("weathered_") || body.ends_with("_weathered") {
        Some(2)
    } else if body.starts_with("exposed_") || body.ends_with("_exposed") {
        Some(1)
    } else {
        Some(0)
    }
}

/// 根据音符盒正下方方块名判定对应乐器音色；铜块按氧化程度映射为 0..=3 档铜号角。
pub fn instrument_for_block(below_name: &str) -> NoteInstrument {
    let body = short_name(below_name);
    let tokens: Vec<&str> = body.split('_').collect();
    if let Some(stage) = copper_oxidation(body, &tokens) {
        return NoteInstrument::CopperHorn(stage);
    }
    if body == "soul_sand" || body == "soul_soil" || tokens.contains(&"soul") {
        NoteInstrument::CowBell
    } else if body == "gold_block" || tokens.contains(&"gold") {
        NoteInstrument::Bell
    } else if body == "emerald_block"
        || has_any(
            &tokens,
            &["emerald", "chip", "deep_crystal", "crystal", "circuit"],
        ) && !tokens.contains(&"glass")
            && !tokens.contains(&"sanctum")
        || body == "sanctum_crystal"
    {
        NoteInstrument::Bit
    } else if body == "iron_block"
        || body == "steel_block"
        || has_any(&tokens, &["iron", "steel", "anvil"])
    {
        NoteInstrument::IronXylophone
    } else if body == "bronze_block"
        || has_any(
            &tokens,
            &["glowstone", "beacon", "bronze", "glow", "luminite"],
        )
    {
        NoteInstrument::Pling
    } else if has_any(&tokens, &["ice", "frost"]) {
        NoteInstrument::Chime
    } else if has_any(&tokens, &["clay", "mud", "terracotta"]) {
        NoteInstrument::Flute
    } else if has_any(&tokens, &["cloth", "wool", "carpet"]) {
        NoteInstrument::Guitar
    } else if has_any(&tokens, &["bone", "fossil", "shell"]) {
        NoteInstrument::Xylophone
    } else if has_any(&tokens, &["hay", "straw", "wheat", "reed", "bamboo"]) {
        NoteInstrument::Banjo
    } else if has_any(&tokens, &["pumpkin", "melon", "gourd", "barrel"]) {
        NoteInstrument::Didgeridoo
    } else if has_any(&tokens, &["glass", "pane", "lantern", "lamp"]) {
        NoteInstrument::Hat
    } else if has_any(&tokens, &["sand", "gravel", "silt", "powder"]) {
        NoteInstrument::Snare
    } else if has_any(
        &tokens,
        &[
            "stone",
            "cobble",
            "sandstone",
            "limestone",
            "basalt",
            "obsidian",
            "brick",
            "slate",
            "rift",
            "sanctum",
            "travertine",
            "granite",
            "marble",
            "andesite",
        ],
    ) {
        NoteInstrument::BaseDrum
    } else if has_any(
        &tokens,
        &[
            "wood",
            "wooden",
            "plank",
            "planks",
            "log",
            "timber",
            "bark",
            "chest",
            "workbench",
            "crate",
            "shelf",
            "fence",
            "door",
            "ladder",
            "bookshelf",
            "note",
        ],
    ) {
        NoteInstrument::Bass
    } else {
        NoteInstrument::Harp
    }
}

/// 根据音符盒正上方方块名识别生物头颅叫声；排除活塞头与手持部件等非生物头颅。
pub fn head_voice_for_block(above_name: &str) -> Option<HeadVoice> {
    let body = short_name(above_name);
    if matches!(body, "piston_head" | "sensor_head") || body.starts_with("held_head") {
        return None;
    }
    let is_head = body == "sanctum_trophy"
        || body.ends_with("_head")
        || body.ends_with("_skull")
        || body.ends_with("_trophy")
        || body.starts_with("head_")
        || body.starts_with("skull_");
    if !is_head {
        return None;
    }
    Some(if body == "sanctum_trophy" || body.contains("warden") {
        HeadVoice::Warden
    } else if body.contains("sentinel") {
        HeadVoice::Sentinel
    } else if body.contains("wanderer") {
        HeadVoice::Wanderer
    } else if body.contains("shocker") {
        HeadVoice::Shocker
    } else if body.contains("blinker") {
        HeadVoice::Blinker
    } else if body.contains("crawler") {
        HeadVoice::Crawler
    } else if body.contains("glider") {
        HeadVoice::Glider
    } else if body.contains("villager") {
        HeadVoice::Villager
    } else {
        HeadVoice::Generic
    })
}

/// 综合正上方与正下方方块决定本次是否发声及音色：
/// 生物头颅优先触发叫声；否则正上方必须为空气才触发下方材质乐器。
pub fn resolve_note_voice(above_name: Option<&str>, below_name: Option<&str>) -> Option<NoteVoice> {
    if let Some(above) = above_name {
        if let Some(head) = head_voice_for_block(above) {
            return Some(NoteVoice::Head(head));
        }
        let short = short_name(above);
        if short != "air" && !short.is_empty() {
            return None;
        }
    }
    let instrument = below_name.map_or(NoteInstrument::Harp, instrument_for_block);
    Some(NoteVoice::Instrument(instrument))
}
