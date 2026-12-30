//! 任务书目标详情 → 配方查询 / 算料规划器联动集成测试。

mod common;
mod dock_helpers;

use common::{world, World};
use dock_helpers::{icon_at, tap, texts};
use mw_items::bom::{IngredientPool, StockSource};
use mw_items::stations::StationBook;
use mw_items::{ItemStack, PlayerInv};
use mw_ui::i18n::{item_def_name, tr_args};
use mw_ui::quests::{
    build_quest_hint, diagnose_quest, BlockerReason, Book, Command, Event, JumpTarget, Layer,
    Progress, QuestState, Snapshot,
};
use mw_ui::recipe_planner::{
    build_plan_tree, build_target_board, summarize_ledger, PlanBookmark, PlanBookmarkStore,
    PlanOptions, PlannerCatalog, PlannerRecipe, PlannerRes,
};
use mw_ui::{Button, Data, DrawCmd, DrawList, Key, Screen, Settings, Ui, UiAction, UiEvent};

const WIDE: (f32, f32) = (1100.0, 560.0);
const BOOK: &str = r#"{
 "chapters": [{"id": "base:main", "title": "联动章", "group": "底座", "order": 0}],
 "quests": [
  {"id": "base:gear_goal", "chapter": "base:main", "title": "传动目标", "pos": [0, 0],
   "tasks": [{"type": "craft", "item": "gear", "count": 2}, {"type": "submit", "item": "workbench", "count": 3}],
   "rewards": [{"type": "choice", "options": [{"item": "stick", "count": 4}, {"item": "gear", "count": 1}]}]},
  {"id": "base:empty_goal", "chapter": "base:main", "title": "空目标", "pos": [2, 0], "tasks": []},
  {"id": "base:check_a", "chapter": "base:main", "title": "分支甲", "pos": [0, 2], "tasks": [{"type": "check"}]},
  {"id": "base:check_b", "chapter": "base:main", "title": "分支乙", "pos": [2, 2], "tasks": [{"type": "check"}]},
  {"id": "base:gated", "chapter": "base:main", "title": "任一前置", "pos": [4, 2],
   "requires": ["base:check_a", "base:check_b"], "need": 1, "tasks": [{"type": "craft", "item": "workbench", "count": 1}]}
 ]
}"#;

fn snap(book: Option<Layer>, progress: Progress) -> Snapshot {
    let (revision, player, can_edit, advancements, stats) = (1, 1, false, None, None);
    Snapshot {
        revision,
        player,
        book,
        progress,
        can_edit,
        advancements,
        stats,
    }
}

fn data(w: &World) -> Data<'_> {
    Data {
        items: &w.items,
        recipes: &w.recipes,
    }
}

fn rig(json: &str) -> (Ui, PlayerInv, World) {
    let mut ui = Ui::new(WIDE, Settings::default());
    ui.enable_recipes();
    let layer = Layer::from_json(json).unwrap();
    ui.set_quests(&snap(Some(layer), Progress::default()));
    assert!(ui.open_quests());
    (ui, PlayerInv::new(), world())
}

fn click(ui: &mut Ui, d: &Data, p: &mut PlayerInv, x: f32, y: f32) -> Vec<UiAction> {
    ui.event(&UiEvent::Move { x, y }, d, p, None);
    let mut out = tap(ui, d, p, Button::Left);
    let rel = UiEvent::Release {
        button: Button::Left,
    };
    out.extend(ui.event(&rel, d, p, None));
    out
}

fn node(ui: &mut Ui, d: &Data, p: &mut PlayerInv, id: &str) {
    let r = ui.quests().unwrap().node_rect(id).expect(id);
    click(ui, d, p, r.x + r.w / 2.0, r.y + r.h / 2.0);
}

fn label_click(ui: &mut Ui, d: &Data, p: &mut PlayerInv, s: &str, exact: bool) -> Vec<UiAction> {
    let mut out = DrawList::default();
    ui.draw_screen(d, p, None, &mut out);
    let hit = out.cmds.iter().rev().find_map(|c| match c {
        DrawCmd::Text { x, y, text, .. } if exact && text == s || !exact && text.contains(s) => {
            Some((*x + 2.0, *y + 2.0))
        }
        _ => None,
    });
    let (x, y) = hit.unwrap_or_else(|| panic!("未找到文字 {s}: {:?}", texts(ui, d, p)));
    click(ui, d, p, x, y)
}

fn diff(k: &str, n: &str, h: &str, need: &str, def: &str) -> String {
    let args = [("name", n), ("have", h), ("need", need), ("deficit", def)];
    tr_args(k, &args)
}

#[test]
fn quest_detail_gap_matches_diagnose_and_jumps_to_recipe_lookup() {
    let (mut ui, mut p, w) = rig(BOOK);
    let d = data(&w);
    let (book, probs) = Book::build([&Layer::from_json(BOOK).unwrap()]);
    assert_eq!(probs.len(), 1, "{probs:?}");
    assert_eq!(probs[0].id, "base:empty_goal");
    let mut prog = Progress::default();
    prog.record(&book, Event::Crafted("gear", 1), 100);
    ui.set_quests(&snap(None, prog.clone()));

    let diag = diagnose_quest(&book, &prog, "base:gear_goal").unwrap();
    assert_eq!(
        (diag.state, diag.incomplete_tasks.len()),
        (QuestState::Open, 2)
    );
    assert_eq!(
        (
            diag.incomplete_tasks[0].remaining,
            diag.incomplete_tasks[1].remaining
        ),
        (1, 3)
    );
    assert_eq!(
        diag.incomplete_tasks[0].targets,
        [JumpTarget::Item("gear".into())]
    );

    node(&mut ui, &d, &mut p, "base:gear_goal");
    let m1 = tr_args("ui.flow.missing", &[("n", "1")]);
    let m3 = tr_args("ui.flow.missing", &[("n", "3")]);
    let shown = texts(&ui, &d, &p);
    assert!(
        shown.iter().any(|t| t.contains("1/2") && t.contains(&m1)),
        "{shown:?}"
    );
    assert!(
        shown.iter().any(|t| t.contains("0/3") && t.contains(&m3)),
        "{shown:?}"
    );

    label_click(&mut ui, &d, &mut p, "1/2", false);
    assert!(matches!(ui.screen, Screen::Recipes(_)));
    let acts = ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    assert!(!acts.contains(&UiAction::Closed) && matches!(ui.screen, Screen::Quests));
    assert_eq!(ui.quests().unwrap().selected(), Some("base:gear_goal"));
    assert!(texts(&ui, &d, &p).iter().any(|t| t.contains(&m1)));

    let cat = PlannerCatalog::from_registries(&w.items, &w.recipes, &StationBook::default());
    let JumpTarget::Item(k) = &diag.incomplete_tasks[0].targets[0] else {
        panic!("item")
    };
    let pool = IngredientPool::new();
    let tree = build_plan_tree(
        &cat,
        PlannerRes::Item(k.clone()),
        1,
        &pool,
        &PlanOptions::default(),
    );
    let ledger = summarize_ledger(&tree, &pool);
    assert_eq!(tree.nodes[0].gross_need, 1);
    assert!(ledger
        .raw_items
        .iter()
        .all(|l| l.have == 0 && l.net_shortage == l.gross_need));
}

#[test]
fn plan_panel_shortage_tracks_inventory_and_matches_ledger() {
    let w = world();
    let d = data(&w);
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    ui.open_inventory(true);
    let r = ui.dock_rect().unwrap();
    click(&mut ui, &d, &mut p, r.x + 40.0, r.bottom() - 12.0);
    for c in "齿轮".chars() {
        ui.event(&UiEvent::Char(c), &d, &mut p, None);
    }
    let (x, y) = icon_at(&ui, &d, &p, w.items.id("gear").unwrap(), r.x);
    click(&mut ui, &d, &mut p, x, y);
    label_click(&mut ui, &d, &mut p, "算料", true);

    let cat = PlannerCatalog::from_registries(&w.items, &w.recipes, &StationBook::default());
    let opts = PlanOptions {
        reuse_held_stock: false,
        max_depth: 4,
        ..Default::default()
    };
    let pool = IngredientPool::new();
    let tree = build_plan_tree(&cat, PlannerRes::Item("gear".into()), 1, &pool, &opts);
    let first = &summarize_ledger(&tree, &pool).raw_items[0];
    let PlannerRes::Item(raw_key) = &first.res else {
        panic!("raw")
    };
    let raw_id = w.items.id(raw_key).unwrap();
    let (name, need, def) = (
        item_def_name(w.items.get(raw_id)),
        first.gross_need.to_string(),
        first.net_shortage.to_string(),
    );
    assert!(texts(&ui, &d, &p).contains(&diff("ui.bom.tip.diff_short", &name, "0", &need, &def)));
    p.inv
        .set(0, Some(ItemStack::new(raw_id, first.gross_need as u32)));
    assert!(texts(&ui, &d, &p).contains(&diff("ui.bom.tip.diff_ok", &name, &need, &need, "0")));
}

#[test]
fn empty_completed_and_choice_reward_states_are_consistent() {
    let mut empty = Ui::new(WIDE, Settings::default());
    assert!(!empty.open_quests() && empty.quest_goal(&world().items).is_none());

    let (mut ui, mut p, w) = rig(BOOK);
    let d = data(&w);
    let (book, probs) = Book::build([&Layer::from_json(BOOK).unwrap()]);
    assert!(probs.iter().any(|pr| pr.id == "base:empty_goal"));
    let mut prog = Progress::default();
    assert!(diagnose_quest(&book, &prog, "base:empty_goal").is_none());
    assert!(build_quest_hint(&book, &prog, "base:empty_goal", 1, false).is_none());
    assert!(ui.quests().unwrap().node_rect("base:empty_goal").is_none());

    let gated = build_quest_hint(&book, &prog, "base:gated", 1, false).unwrap();
    assert!(gated
        .reasons
        .iter()
        .any(|r| matches!(r, BlockerReason::MissingRequires { needed: 1, .. })));
    node(&mut ui, &d, &mut p, "base:gated");
    assert!(texts(&ui, &d, &p).iter().any(|t| t.contains("还缺 1")));

    prog.record(&book, Event::Crafted("gear", 2), 100);
    let q = book.quest("base:gear_goal").unwrap();
    let (_, done) = prog.submit(q, |k| if k == "workbench" { 3 } else { 0 }, 100);
    assert!(done && prog.state(q) == QuestState::Done);
    ui.set_quests(&snap(None, prog));
    node(&mut ui, &d, &mut p, "base:gear_goal");
    assert!(!texts(&ui, &d, &p).iter().any(|t| t.contains("还缺")));
    let label = item_def_name(w.items.get(w.items.id("gear").unwrap()));
    label_click(&mut ui, &d, &mut p, &format!("{label} ×1"), false);
    let claim = UiAction::Quest(Command::Claim {
        quest: "base:gear_goal".into(),
        picks: vec![1],
    });
    assert!(label_click(&mut ui, &d, &mut p, "领取", false).contains(&claim));
}

#[test]
fn order_independent_determinism_across_quest_and_planner_inputs() {
    let mut rev = Layer::from_json(BOOK).unwrap();
    rev.quests.reverse();
    rev.quests.iter_mut().for_each(|q| q.requires.reverse());
    let rev_json = serde_json::to_string(&rev).unwrap();
    let (b1, _) = Book::build([&Layer::from_json(BOOK).unwrap()]);
    let (b2, _) = Book::build([&rev]);
    let (mut p1, mut p2) = (Progress::default(), Progress::default());
    p1.record(&b1, Event::Crafted("gear", 1), 10);
    p2.record(&b2, Event::Crafted("gear", 1), 10);
    assert_eq!(
        diagnose_quest(&b1, &p1, "base:gear_goal"),
        diagnose_quest(&b2, &p2, "base:gear_goal")
    );
    let ((mut u1, _, w1), (mut u2, _, w2)) = (rig(BOOK), rig(&rev_json));
    u1.set_quests(&snap(None, p1));
    u2.set_quests(&snap(None, p2));
    assert_eq!(u1.quest_goal(&w1.items), u2.quest_goal(&w2.items));

    let mk = |id: &str, st: &str, tier: u8, i: &str, n: u64, o: &str| PlannerRecipe {
        id: id.into(),
        station: st.into(),
        min_tier: tier,
        inputs: vec![(PlannerRes::Item(i.into()), n)],
        output: (PlannerRes::Item(o.into()), 1),
        byproducts: vec![],
        time_ms: 1000,
        energy: 20,
    };
    let (r0, r1) = (
        mk("r_a", "press", 1, "ore", 2, "plate"),
        mk("r_b", "asm", 2, "plate", 3, "gear"),
    );
    let (mut c1, mut c2) = (PlannerCatalog::default(), PlannerCatalog::default());
    c1.push_recipe(r0.clone());
    c1.push_recipe(r1.clone());
    c2.push_recipe(r1);
    c2.push_recipe(r0);
    let mut pool = IngredientPool::new();
    pool.add_item(StockSource::PlayerMain, "ore", 4);
    let mut store = PlanBookmarkStore::default();
    let mut bm = PlanBookmark::new("传动", PlannerRes::Item("gear".into()), 1);
    bm.pinned_hud = true;
    store.upsert(bm).unwrap();
    assert_eq!(
        build_target_board(&store, &c1, &pool)
            .encode_json()
            .unwrap(),
        build_target_board(&store, &c2, &pool)
            .encode_json()
            .unwrap()
    );
}
