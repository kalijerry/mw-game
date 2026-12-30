//! Curated recovery paths through the registered industrial recipes.

use mw_items::{ItemId, ItemRegistry, Recipe};

use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::i18n::{item_def_name, tr, tr_args};
use crate::theme::TEXT_SIZE;
use crate::tokens::Radius;
use crate::widgets::{button_state, ButtonState};
use crate::Data;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Recovery {
    pub item: ItemId,
    pub active: bool,
    pub complete: bool,
    pub total: usize,
    pub recirculates: bool,
}

type Step = (&'static str, &'static str);

const WASH_IRON: Step = ("shardm_ore_wash_iron", "powder_iron");

fn steps(key: &str) -> Option<(&'static [Step], bool)> {
    Some(match key {
        // ore_byproducts registers tailings as a second output of WASH_IRON.
        "tailings" => (
            &[("shardm_ore_separate_iron", "iron_dust"), WASH_IRON],
            true,
        ),
        "slag" => (&[("shardm_route_slag_iron", "iron_dust"), WASH_IRON], false),
        "soot" => (
            &[
                ("shardm_route_soot_zinc", "powder_zinc"),
                ("shardm_grade_smelt_powder_zinc", "ingot_zinc"),
            ],
            false,
        ),
        // ore_route_byproducts registers sulfur as a second output of iron flotation.
        "powder_sulfur" => (
            &[
                ("shardm_route_reagent", "flotation_reagent"),
                ("shardm_route_float_washed_iron", "concentrate_iron"),
            ],
            true,
        ),
        "powder_nickel" => (&[("shardm_route_nickel_dust", "ingot_nickel")], false),
        _ => return None,
    })
}

/// Follow the contiguous steps in the same scoped recipe registry as the lookup cards.
pub(super) fn trace<'a>(
    data: &Data<'a>,
    item: ItemId,
    active: bool,
) -> Option<(Recovery, Vec<&'a Recipe>)> {
    let (path, loops) = steps(&data.items.get(item).key)?;
    let mut input = item;
    let mut recipes = Vec::new();
    for &(id, output) in path {
        let Some(recipe) = data.recipes.get(id) else {
            break;
        };
        if data.items.id(output) != Some(recipe.output.item)
            || !recipe.ingredients().iter().any(|stack| stack.item == input)
        {
            break;
        }
        recipes.push(recipe);
        input = recipe.output.item;
    }
    let complete = recipes.len() == path.len();
    (!recipes.is_empty()).then_some((
        Recovery {
            item,
            active,
            complete,
            total: path.len(),
            recirculates: complete && loops,
        },
        recipes,
    ))
}

pub(super) fn draw(
    out: &mut DrawList,
    r: Rect,
    route: Recovery,
    category: usize,
    pointer: (f32, f32),
) {
    if !route.active {
        let state = ButtonState {
            hover: r.contains(pointer.0, pointer.1),
            ..ButtonState::default()
        };
        button_state(out, r, &tr("ui.lookup.recovery"), state);
        return;
    }
    let tokens = out.look.tokens();
    let radius = Radius::R2.corners();
    out.fill_rounded(r, radius, tokens.surface_elevated);
    out.frame_rounded(r, radius, tokens.border_default, 1.0);
    let (key, color) = if !route.complete {
        ("ui.lookup.recovery.partial", tokens.func_danger.fg)
    } else if route.recirculates {
        ("ui.lookup.recovery.recirculates", tokens.text_primary)
    } else {
        ("ui.lookup.recovery.progress", tokens.text_primary)
    };
    let label = tr_args(
        key,
        &[
            ("step", &(category + 1).to_string()),
            ("total", &route.total.to_string()),
        ],
    );
    out.styled_text(
        r.x + r.w / 2.0,
        r.y + 4.0,
        label,
        TEXT_SIZE,
        FontStyle::Regular,
        Some((r.w - 8.0).max(0.0)),
        color,
        Align::Center,
    );
}

pub(super) fn tip(reg: &ItemRegistry, route: Recovery) -> Vec<String> {
    let mut lines = vec![item_def_name(reg.get(route.item))];
    if !route.active {
        lines.push(tr("ui.lookup.recovery.hint"));
    } else if route.recirculates {
        lines.push(tr("ui.lookup.recovery.return_hint"));
    }
    lines.push(tr("ui.lookup.recovery.backup"));
    lines
}
