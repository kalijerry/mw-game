//! 工艺卡的内容与卡物品互转，以及拆方块时收卡。

use crate::VaultNet;
use mw_world::{BlockAccess, BlockPos};

use mw_items::{Grid, ItemId, ItemRegistry, ItemStack, RecipeRegistry};
use mw_vault::card::{Amount, Card, CardKind};
use mw_vault::codec::{decode_card, encode_card, Names};
use mw_vault::media::Medium;
use mw_vault::Key;

/// 卡内容在物品附加数据里的键名。
pub const CARD_ENTRY: &str = "vault.card";
const ASM: &str = "vault_rcard_asm";
const PROC: &str = "vault_rcard_proc";
/// 装配卡每批的实际用时。
const ASSEMBLY_MS: u64 = 1_000;
/// 加工卡没有配方时长可抄时的预计用时，只用于超时提示：超过三倍才算超时。
/// 机器一批要几秒到几十秒，给短了会在正常加工时就报“超时未出货”。
const PROCESS_MS: u64 = 20_000;

/// 一格摆放：物品编号与数量。
pub type Cell = Option<(u32, u32)>;

/// 编码终端里摆好的内容。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PatternDraft {
    /// 加工模式：输入不按形状，产物自己填。
    pub processing: bool,
    /// 九个输入格，按行排列。
    pub inputs: [Cell; 9],
    /// 仅加工模式使用，第一项是主产物。
    pub outputs: [Cell; 3],
    /// 加工模式下超过九格的额外物品输入：（物品编号，数量）。
    pub extra_inputs: Vec<(u32, u32)>,
    /// 加工模式下超过三格的额外物品输出：（物品编号，数量）。
    pub extra_outputs: Vec<(u32, u32)>,
    /// 加工模式的流体输入：（流体登记键，毫升）。
    pub fluid_inputs: Vec<(String, u32)>,
    /// 加工模式的流体输出：（流体登记键，毫升）。
    pub fluid_outputs: Vec<(String, u32)>,
}

/// 写卡失败的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternError {
    /// 合成模式下摆放没有对应配方。
    NoRecipe,
    /// 加工模式下缺输入或产物。
    Incomplete,
    /// 背包和网络里都没有空白工艺卡。
    NoBlank,
    /// 流体登记键不在当前工厂表里。
    UnknownFluid,
}

/// 物品名互查。流体还没有进工艺卡界面，按编号原样记。
/// 按物品表互查名称。
pub struct ItemNames<'a>(pub &'a ItemRegistry);

impl Names for ItemNames<'_> {
    fn name(&self, medium: Medium, key: Key) -> Option<String> {
        match medium {
            Medium::Fluid => Some(key.to_string()),
            Medium::Item => {
                ((key as usize) < self.0.len()).then(|| self.0.get(ItemId(key)).key.clone())
            }
        }
    }

    fn key(&self, medium: Medium, name: &str) -> Option<Key> {
        match medium {
            Medium::Fluid => name.parse().ok(),
            Medium::Item => self.0.id(name).map(|i| i.0),
        }
    }
}

fn merged_items(cells: &[Cell], extra: &[(u32, u32)]) -> Vec<Amount> {
    let mut out: Vec<Amount> = Vec::new();
    let pairs = cells.iter().flatten().copied().chain(extra.iter().copied());
    for (key, n) in pairs {
        if n == 0 {
            continue;
        }
        match out
            .iter_mut()
            .find(|a| a.medium == Medium::Item && a.key == key)
        {
            Some(a) => a.qty += u64::from(n),
            None => out.push(Amount::item(key, u64::from(n))),
        }
    }
    out
}

fn push_fluids(
    out: &mut Vec<Amount>,
    fluids: &[(String, u32)],
    fluid_id: &dyn Fn(&str) -> Option<u32>,
) -> Result<(), PatternError> {
    for (key, ml) in fluids {
        if *ml == 0 {
            continue;
        }
        let id = fluid_id(key).ok_or(PatternError::UnknownFluid)?;
        match out
            .iter_mut()
            .find(|a| a.medium == Medium::Fluid && a.key == id)
        {
            Some(a) => a.qty += u64::from(*ml),
            None => out.push(Amount::fluid(id, u64::from(*ml))),
        }
    }
    Ok(())
}

/// 合成模式的成品。
/// 合成模式下摆放对应的成品。
pub fn assembled(recipes: &RecipeRegistry, draft: &PatternDraft) -> Option<ItemStack> {
    let mut g = Grid::new(3, 3);
    for (i, c) in draft.inputs.iter().enumerate() {
        if let Some((k, _)) = c {
            g.cells.set(i, Some(ItemStack::new(ItemId(*k), 1)));
        }
    }
    g.find(recipes).map(|r| r.output)
}

/// 摆放里有没有合成手具。库网的合成卡会把配料全部吃掉，所以带手具的摆放不能写成卡。
fn uses_grid_tool(items: &ItemRegistry, draft: &PatternDraft) -> bool {
    let mut cells = draft.inputs.iter().flatten();
    cells.any(|&(k, _)| (k as usize) < items.len() && items.is_grid_tool(ItemId(k)))
}

/// 编码终端摆好的内容对应的卡（不支持流体键）。
pub fn card_of(recipes: &RecipeRegistry, draft: &PatternDraft) -> Result<Card, PatternError> {
    card_of_with(recipes, draft, &|_| None)
}

/// 编码终端摆好的内容对应的卡；`fluid_id` 把流体登记键换算成工厂流体编号。
pub fn card_of_with(
    recipes: &RecipeRegistry,
    draft: &PatternDraft,
    fluid_id: &dyn Fn(&str) -> Option<u32>,
) -> Result<Card, PatternError> {
    let (kind, inputs, outputs) = if draft.processing {
        let mut i = merged_items(&draft.inputs, &draft.extra_inputs);
        let mut o = merged_items(&draft.outputs, &draft.extra_outputs);
        push_fluids(&mut i, &draft.fluid_inputs, fluid_id)?;
        push_fluids(&mut o, &draft.fluid_outputs, fluid_id)?;
        if i.is_empty() || o.is_empty() {
            return Err(PatternError::Incomplete);
        }
        (CardKind::Process, i, o)
    } else {
        let out = assembled(recipes, draft).ok_or(PatternError::NoRecipe)?;
        let ones = draft.inputs.map(|c| c.map(|(k, _)| (k, 1)));
        let made = Amount::item(out.item.0, u64::from(out.count));
        (CardKind::Assembly, merged_items(&ones, &[]), vec![made])
    };
    Ok(Card {
        id: 0,
        kind,
        priority: 0,
        inputs,
        outputs,
        duration_ms: match kind {
            CardKind::Assembly => ASSEMBLY_MS,
            CardKind::Process => PROCESS_MS,
        },
        machine: None,
        maybe: Vec::new(),
    })
}

/// 一张卡物品里的内容；不是写好的卡时为 `None`。
/// 读出卡物品的内容。
pub fn read_card(items: &ItemRegistry, stack: ItemStack) -> Option<Card> {
    let bytes = items.entry(stack, CARD_ENTRY)?;
    decode_card(&bytes, &ItemNames(items)).ok()
}

/// 把编码后的卡做成物品。
pub fn card_stack(items: &ItemRegistry, bytes: Vec<u8>) -> Option<ItemStack> {
    let card = decode_card(&bytes, &ItemNames(items)).ok()?;
    let key = if card.kind == CardKind::Process {
        PROC
    } else {
        ASM
    };
    let id = items.id(key)?;
    Some(items.with_entry(ItemStack::new(id, 1), CARD_ENTRY, Some(bytes)))
}

/// 按摆放直接写出一张卡物品（不支持流体键）；摆放不成立时为 `None`。空白卡由调用方扣。
pub fn written_card(
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    draft: &PatternDraft,
) -> Option<ItemStack> {
    written_card_with(items, recipes, draft, &|_| None)
}

/// 按摆放写出一张卡物品，支持用 `fluid_id` 把流体登记键换算成流体编号。
pub fn written_card_with(
    items: &ItemRegistry,
    recipes: &RecipeRegistry,
    draft: &PatternDraft,
    fluid_id: &dyn Fn(&str) -> Option<u32>,
) -> Option<ItemStack> {
    if !draft.processing && uses_grid_tool(items, draft) {
        return None;
    }
    let card = card_of_with(recipes, draft, fluid_id).ok()?;
    card_stack(items, encode_card(&card, &ItemNames(items)).ok()?)
}

impl VaultNet {
    /// 拆掉的装配台和供料口里的卡，收成物品交还。
    pub fn reap_cards(&mut self, items: &ItemRegistry, world: &dyn BlockAccess) -> Vec<ItemStack> {
        let gone: Vec<BlockPos> = self
            .providers
            .iter()
            .map(|(pos, _)| pos)
            .filter(|&pos| world.block(pos).is_some() && self.site().role_at(pos).is_none())
            .collect();
        gone.into_iter()
            .flat_map(|pos| self.providers.remove(pos))
            .filter_map(|bytes| card_stack(items, bytes))
            .collect()
    }
}
