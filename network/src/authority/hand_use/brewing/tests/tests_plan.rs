//! `plan_use` 带载荷药水、空手 `Quiet`、延迟写入、燃料上限与 `Break` 清理回归测试。

use super::{brewing_plan_use, make_host};
use crate::authority::act_views::DropsSnap;
use crate::authority::command::AuthorityCommand;
use crate::authority::fishing::Used;
use crate::authority::hand_use::cauldron::plan_use as cauldron_plan_use;
use crate::authority::hand_use::post::on_break;
use mw_actions::base::BaseViews;
use mw_coord::Coord;
use mw_items::ItemStack;
use mw_mod_terrain::{BreakSpec, TerrainRead};
use mw_sandbox::brewing::{BrewingStand, BREWING_STAND, CAULDRON, MAX_FUEL_COUNT};
use mw_sandbox::brewing_recipes::{
    effect_code, BrewBottle, PotionForm, POTION_PAYLOAD_DOMAIN, POTION_PAYLOAD_VERSION,
};
use mw_sandbox::cauldron::Cauldron;
use mw_session::PlayerId;
use mw_world::BlockId;

struct TestTerrain {
    cell: [Coord; 3],
    id: BlockId,
}

impl TerrainRead for TestTerrain {
    fn block(&self, pos: [Coord; 3]) -> Option<BlockId> {
        Some(if pos == self.cell {
            self.id
        } else {
            BlockId(0)
        })
    }
    fn chunk_rev(&self, _chunk: [Coord; 3]) -> Option<u64> {
        Some(1)
    }
    fn break_spec(&self, _block: BlockId) -> Option<BreakSpec> {
        None
    }
    fn solid(&self, pos: [Coord; 3]) -> bool {
        pos == self.cell
    }
    fn block_id(&self, name: &str) -> Option<BlockId> {
        match name {
            BREWING_STAND => Some(BlockId(1)),
            CAULDRON => Some(BlockId(2)),
            _ => Some(BlockId(0)),
        }
    }
}

#[test]
fn plan_use_handles_payload_potion_quiet_inspect_deferred_write_fuel_cap_and_break() {
    let mut st = make_host();
    let pos = [1 as Coord, 1, 1];
    let stand_id = BlockId(1);
    let cauldron_id = BlockId(2);
    let potion_item = st.players.registry().id("potion").unwrap();
    let speed_spec = BrewBottle::Potion {
        effect: effect_code::SPEED,
        amplifier: 0,
        duration_ms: 180_000,
        form: PotionForm::Drink,
        extended: false,
    };
    let mut raw = vec![POTION_PAYLOAD_VERSION];
    raw.extend_from_slice(&speed_spec.encode());
    let carried = st.players.registry().with_entry(
        ItemStack::new(potion_item, 1),
        &format!("payload.{POTION_PAYLOAD_DOMAIN}"),
        Some(raw),
    );

    // 空手查看空炼药台返回 Used::Quiet（不走 empty outcome）。
    let terrain_stand = TestTerrain {
        cell: pos,
        id: stand_id,
    };
    let snap = st.players.snap(PlayerId(1), Some([0.5, 1.0, 0.5]));
    let boxes = st.chests.snap(&[]);
    let drops = DropsSnap::new(None, 0);
    let views = BaseViews {
        player: &snap,
        terrain: &terrain_stand,
        containers: &boxes,
        drops: &drops,
        gate: &mw_runtime::action::OpenGate,
    };
    let used = brewing_plan_use(&mut st, &views, PlayerId(1), pos).unwrap();
    assert!(matches!(used, Some(Used::Quiet(_))));

    // 带载荷成品药水放入炼药台：提交前工作站表不得被脏写。
    let mut core = st.players.state.core(1).unwrap().clone();
    core.survival.inv.set(0, Some(carried));
    st.players.state.insert(1, core, 0);
    let snap2 = st.players.snap(PlayerId(1), Some([0.5, 1.0, 0.5]));
    let views2 = BaseViews {
        player: &snap2,
        terrain: &terrain_stand,
        containers: &boxes,
        drops: &drops,
        gate: &mw_runtime::action::OpenGate,
    };
    let used_b = brewing_plan_use(&mut st, &views2, PlayerId(1), pos).unwrap();
    assert!(matches!(used_b, Some(Used::CommitThen(_, _))));
    assert!(
        st.tools.brewing.stands.is_empty(),
        "plan_use 不得提前写入状态"
    );

    // 带载荷成品药水倒入炼药锅同样匹配 ResKey 且延迟写入。
    let terrain_c = TestTerrain {
        cell: pos,
        id: cauldron_id,
    };
    let views_c = BaseViews {
        player: &snap2,
        terrain: &terrain_c,
        containers: &boxes,
        drops: &drops,
        gate: &mw_runtime::action::OpenGate,
    };
    let used_c = cauldron_plan_use(&mut st, &views_c, PlayerId(1), pos).unwrap();
    assert!(matches!(used_c, Some(Used::CommitThen(_, _))));
    assert!(st.tools.cauldrons.cauldrons.is_empty());

    // 燃料上限 64：首次装填会立即激活 1 份为 20 次余量，再补 1 份到满槽，继续装填被拒绝。
    let mut stand = BrewingStand::new();
    assert!(stand.add_fuel(MAX_FUEL_COUNT));
    assert_eq!(stand.fuel_count, MAX_FUEL_COUNT - 1);
    assert!(stand.add_fuel(1));
    assert_eq!(stand.fuel_count, MAX_FUEL_COUNT);
    assert!(!stand.add_fuel(1));
    assert_eq!(stand.fuel_count, MAX_FUEL_COUNT);

    // Break 清理工作站记录。
    let key = (st.route.cur_dim.as_str().to_owned(), pos);
    st.tools.brewing.stands.insert(key.clone(), stand);
    st.tools
        .cauldrons
        .cauldrons
        .insert(key.clone(), Cauldron::new());
    on_break(
        &mut st,
        &AuthorityCommand::Break {
            pos,
            face: 0,
            expect_chunk_rev: 0,
        },
    );
    assert!(!st.tools.brewing.stands.contains_key(&key));
    assert!(!st.tools.cauldrons.cauldrons.contains_key(&key));
}
