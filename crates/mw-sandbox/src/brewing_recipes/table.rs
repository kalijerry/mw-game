//! 炼药台酿造反应表、延长/强化/发酵反转与喷溅/滞留升级规则。

use super::{
    effect_code, short_key, BrewBottle, PotionForm, DEFAULT_DURATION_MS, EXTENDED_DURATION_MS,
    FROST_DURATION_MS, LINGERING_TIME_DIV, STRONG_DURATION_MS,
};

/// 计算单瓶 `bottle` 与原料 `ingredient` 酿造后的结果；不匹配返回 `None`。
pub fn brew_step(bottle: BrewBottle, ingredient: &str) -> Option<BrewBottle> {
    let ing = short_key(ingredient);
    match bottle {
        BrewBottle::Water => match ing {
            "ember_wart" => Some(BrewBottle::Awkward),
            "glow_dust" => Some(BrewBottle::Thick),
            "ferment_paste" => Some(BrewBottle::Potion {
                effect: effect_code::WEAKNESS,
                amplifier: 0,
                duration_ms: 90_000,
                form: PotionForm::Drink,
                extended: false,
            }),
            "signal_wire" | "berry" | "fiber" | "shroom_brown" => Some(BrewBottle::Mundane),
            _ => None,
        },
        BrewBottle::Awkward => awkward_result(ing),
        BrewBottle::Potion {
            effect,
            amplifier,
            duration_ms,
            form,
            extended,
        } => modify_potion(effect, amplifier, duration_ms, form, extended, ing),
        BrewBottle::Mundane | BrewBottle::Thick => None,
    }
}

fn awkward_result(ing: &str) -> Option<BrewBottle> {
    let (effect, duration_ms) = match ing {
        "ice_ball" | "specialty_frost_moss" => (effect_code::FROSTBITE, FROST_DURATION_MS),
        "specialty_red_crystal" | "blaze_powder" => (effect_code::STRENGTH, DEFAULT_DURATION_MS),
        "bloom_gold" | "berry" => (effect_code::REGENERATION, 45_000),
        "flower_blue" | "ice" => (effect_code::WATER_BREATHING, DEFAULT_DURATION_MS),
        "glow_fern" => (effect_code::NIGHT_VISION, DEFAULT_DURATION_MS),
        "shroom_brown" => (effect_code::POISON, 45_000),
        "torch" | "coal" => (effect_code::FIRE_RESIST, DEFAULT_DURATION_MS),
        "fiber" | "stick" => (effect_code::SPEED, DEFAULT_DURATION_MS),
        "bloom_white" => (effect_code::SLOW_FALLING, 90_000),
        "flower_violet" => (effect_code::JUMP_BOOST, DEFAULT_DURATION_MS),
        "quartz" => (effect_code::INSTANT_HEALTH, 0),
        _ => return None,
    };
    Some(BrewBottle::Potion {
        effect,
        amplifier: 0,
        duration_ms,
        form: PotionForm::Drink,
        extended: false,
    })
}

fn modify_potion(
    effect: u8,
    amplifier: u8,
    duration_ms: u64,
    form: PotionForm,
    extended: bool,
    ing: &str,
) -> Option<BrewBottle> {
    let instant = BrewBottle::is_instant_effect(effect);
    match ing {
        "signal_wire" if !instant && !extended && amplifier == 0 => Some(BrewBottle::Potion {
            effect,
            amplifier,
            duration_ms: duration_ms.max(EXTENDED_DURATION_MS),
            form,
            extended: true,
        }),
        "glow_dust" if !extended && amplifier == 0 => Some(BrewBottle::Potion {
            effect,
            amplifier: 1,
            duration_ms: if instant {
                0
            } else {
                (duration_ms / 2).clamp(15_000, STRONG_DURATION_MS)
            },
            form,
            extended: false,
        }),
        "ferment_paste" => invert_effect(effect).map(|inv| BrewBottle::Potion {
            effect: inv,
            amplifier,
            duration_ms: if BrewBottle::is_instant_effect(inv) {
                0
            } else {
                duration_ms.max(90_000)
            },
            form,
            extended,
        }),
        "burst_powder" if form == PotionForm::Drink => Some(BrewBottle::Potion {
            effect,
            amplifier,
            duration_ms,
            form: PotionForm::Splash,
            extended,
        }),
        "mist_essence" if form == PotionForm::Splash => Some(BrewBottle::Potion {
            effect,
            amplifier,
            duration_ms: if instant {
                0
            } else {
                (duration_ms / LINGERING_TIME_DIV).max(1_000)
            },
            form: PotionForm::Lingering,
            extended,
        }),
        _ => None,
    }
}

/// 发酵膏反转映射表。
pub const fn invert_effect(effect: u8) -> Option<u8> {
    Some(match effect {
        effect_code::SPEED | effect_code::JUMP_BOOST => effect_code::SLOWNESS,
        effect_code::INSTANT_HEALTH | effect_code::POISON => effect_code::INSTANT_DAMAGE,
        effect_code::NIGHT_VISION => effect_code::INVISIBILITY,
        effect_code::STRENGTH => effect_code::WEAKNESS,
        _ => return None,
    })
}
