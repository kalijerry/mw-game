//! 厂房控制柜的启停按钮、港口调度台的换航线按钮和货运车站的线路按钮：单机直接设，联机发 `Configure` 命令，权限由服务端核对。

use super::machine::KIND_CONFIGURE;
use super::{MachineCmd, VoxelUi};
use mw_items::ItemRegistry;
use mw_play::{SiteAction, SiteValue};
use mw_play::{SWITCH_OFF, SWITCH_ON};
use mw_ui::i18n::{item_def_name, tr, tr_args};
use mw_world::BlockPos;

/// 按钮要做的事。
#[derive(Clone, Debug, PartialEq, Eq)]
enum Order {
    /// 控制柜开还是关。
    Switch(bool),
    /// 调度台换成几号航线，0 是停航。
    Lane(u16),
    /// 仓库换发货单，值是整条设置文本。
    Ship(String),
    /// 发射场下令，值是整条设置文本。
    Launch(String),
    /// 货运车站改线路号或发车间隔，值是整条设置文本。
    Rail(String),
}

/// 仓库发货按钮的键前缀，与工厂设置命令相同。
const SHIP: &str = "bay:";

/// 仓库发货按钮的文字，带上玩家看的物品名。
fn ship_label(key: &str, items: &ItemRegistry) -> Option<String> {
    let item = key.strip_prefix(SHIP)?;
    Some(match item {
        "" => tr("ui.site.act.ship_off"),
        item => {
            let found = items.id(item).map(|i| item_def_name(items.get(i)));
            let name = found.unwrap_or_else(|| item.to_owned());
            tr_args("ui.site.act.ship", &[("item", &name)])
        }
    })
}

/// 灶台、统筹台、合同和货运车站上带物品名的按钮与行：键前缀，对应的文案键。
const KITCHEN: [(&str, &str); 20] = [
    ("haul_need:", "ui.site.row.haul_need"),
    ("rail_wagon:", "ui.site.row.rail_wagon"),
    ("rail_loco:", "ui.site.row.rail_loco"),
    ("rail_car:", "ui.site.row.rail_car"),
    ("rail_gear:", "ui.site.row.rail_gear"),
    ("contract_need:", "ui.site.row.contract_need"),
    ("contract_pay:", "ui.site.row.contract_pay"),
    ("contract_swapfor:", "ui.site.row.contract_swapfor"),
    ("cook:", "ui.site.act.cook"),
    ("prep:", "ui.site.act.prep"),
    ("pantry:", "ui.site.row.pantry"),
    ("recipe:", "ui.site.row.recipe"),
    ("works:", "ui.site.act.works"),
    ("works_order:", "ui.site.row.works_order"),
    ("works_line:", "ui.site.row.works_line"),
    ("works_line_slow:", "ui.site.row.works_line_slow"),
    ("works_line_wait:", "ui.site.row.works_line_wait"),
    ("works_lack:", "ui.site.row.works_lack"),
    ("works_kept:", "ui.site.row.works_kept"),
    ("works_ask:", "ui.site.row.works_ask"),
];

/// 灶台和统筹台上带物品名的按钮和行；`n` 只有行用得到。
fn kitchen(key: &str, n: &str, items: &ItemRegistry) -> Option<String> {
    let (item, text) = KITCHEN
        .iter()
        .find_map(|(prefix, text)| Some((key.strip_prefix(prefix)?, *text)))?;
    let named = |id: &str| {
        let found = items.id(id).map(|i| item_def_name(items.get(i)));
        found.unwrap_or_else(|| id.to_owned())
    };
    // 菜谱行的值是“料:件数,料:件数”。
    let list: Vec<String> = n
        .split(',')
        .map(|part| match part.split_once(':') {
            Some((id, count)) => format!("{} ×{count}", named(id)),
            None => part.to_owned(),
        })
        .collect();
    let n = list.join("，");
    Some(tr_args(text, &[("item", &named(item)), ("n", &n)]))
}

/// 盘面格子按钮的字样；不是格子按钮返回 `None`。
pub(super) fn cell_face(key: &str) -> Option<String> {
    let (_, face) = key.strip_prefix("cell:")?.split_once(':')?;
    Some(face.to_owned())
}

/// 料仓与菜谱行的文字；不是灶台的行为 `None`。
pub(super) fn kitchen_row(key: &str, value: &SiteValue, items: &ItemRegistry) -> Option<String> {
    match value {
        SiteValue::Text(n) => kitchen(key, n, items),
        _ => None,
    }
}

/// 按钮对应的事；不是这里管的按钮为 `None`。
fn wanted(key: &str) -> Option<Order> {
    match key {
        SWITCH_ON => Some(Order::Switch(true)),
        SWITCH_OFF => Some(Order::Switch(false)),
        go if mw_play::parse_launch(go).is_some() => Some(Order::Launch(go.to_owned())),
        ship if ship.starts_with(SHIP) => Some(Order::Ship(ship.to_owned())),
        haul if mw_play::parse_haul(haul).is_some() => Some(Order::Rail(haul.to_owned())),
        rail if rail_order(rail).is_some() => Some(Order::Rail(rail.to_owned())),
        lane => mw_play::parse_lane(lane).map(Order::Lane),
    }
}

/// 车站按钮对应的文案键和数字。
fn rail_order(key: &str) -> Option<(&'static str, u16)> {
    use mw_play::RailSetting as R;
    let pick = |off, on, n: u16| (if n > 0 { on } else { off }, n);
    Some(match mw_play::parse_rail(key)? {
        R::Line(n) => pick("ui.site.act.rail_off", "ui.site.act.rail_line", n),
        R::Slot(n) => pick("ui.site.act.rail_full", "ui.site.act.rail_slot", n),
        R::WaitFull(on) => pick(
            "ui.site.act.rail_wait_off",
            "ui.site.act.rail_wait_on",
            on.into(),
        ),
        R::Takes(n) => pick("ui.site.act.rail_take_all", "ui.site.act.rail_take", n),
        R::Need(n) => pick("ui.site.act.rail_need_off", "ui.site.act.rail_need", n),
        R::Priority(on) => pick(
            "ui.site.act.rail_pri_off",
            "ui.site.act.rail_pri_on",
            on.into(),
        ),
    })
}

/// 换航线、车站、仓库发货和发射按钮的文字；不是这种按钮为 `None`。
pub(super) fn label(key: &str, items: &ItemRegistry) -> Option<String> {
    if let Some(text) = ship_label(key, items).or_else(|| kitchen(key, "", items)) {
        return Some(text);
    }
    if mw_play::parse_launch(key).is_some() {
        return Some(tr(&format!("ui.site.act.{}", key.replace(':', "_"))));
    }
    if let Some((text, n)) = rail_order(key) {
        let n = match mw_play::parse_rail(key) {
            // 车种按名字说。
            Some(mw_play::RailSetting::Takes(n)) if n > 0 => {
                tr(&format!("ui.site.value.rail_kind_{n}"))
            }
            _ => n.to_string(),
        };
        return Some(tr_args(text, &[("n", &n)]));
    }
    if let Some(set) = mw_play::parse_haul(key) {
        return Some(match set {
            mw_play::HaulSetting::Job(n) => tr(&format!("ui.site.act.haul_job_{n}")),
            mw_play::HaulSetting::Parts(n) => {
                tr_args("ui.site.act.haul_parts", &[("n", &n.to_string())])
            }
        });
    }
    match mw_play::parse_lane(key)? {
        0 => Some(tr("ui.site.act.lane_off")),
        n => Some(tr_args("ui.site.act.lane", &[("n", &n.to_string())])),
    }
}

impl VoxelUi {
    /// 灶台、培养站、染缸、苗床和合同台列了所有用得上的料，放入按钮只留背包里有的，免得一屏放不下。
    pub(super) fn held_puts(&mut self, kind: &str, actions: &mut Vec<SiteAction>) {
        const HELD: [&str; 6] = [
            "kitchen",
            "lab",
            "dye",
            "garden",
            "contract",
            "contract_site",
        ];
        if !HELD.contains(&kind) {
            return;
        }
        self.ui.with_survival(|s| {
            actions.retain(|a| match mw_play::parse_put(&a.key) {
                // 染缸的水桶格子一直留着，空手打开也看得出要先加水。
                Some(("bucket_water", _)) => true,
                Some((item, _)) => s.items.id(item).is_some_and(|id| s.inv.inv.count(id) > 0),
                None => true,
            });
        });
    }

    /// 给背包里的每样东西添一个放进开着这台设备进料格的按钮，一次最多一组。
    pub(super) fn deposit_puts(&mut self) {
        let puts = self.ui.with_survival(|s| {
            let mut ids: Vec<_> = (0..s.inv.inv.len())
                .filter_map(|i| Some(s.inv.inv.get(i)?.item))
                .collect();
            // 页面定时刷新时货可能正拿在手上，这样东西的按钮不能丢。
            let cursor = s.inv.cursor.0;
            ids.extend(cursor.map(|c| c.item));
            ids.sort_by_key(|id| id.0);
            ids.dedup();
            let put = |id| {
                let def = s.items.get(id);
                let held = cursor.filter(|c| c.item == id).map_or(0, |c| c.count);
                let n = (s.inv.inv.count(id) + u32::from(held)).min(u32::from(def.max_stack));
                SiteAction {
                    key: format!("put:{}:{n}", def.key).into(),
                    target: "".into(),
                    op: "".into(),
                    args: "".into(),
                }
            };
            ids.into_iter().map(put).collect::<Vec<_>>()
        });
        if let Some(site) = self.site_at.as_mut() {
            site.actions.extend(puts);
        }
    }

    /// 启动、停机或换航线。不是这类按钮返回 `None`，交给别的处理；否则返回失败提示（没有失败为空）。
    pub(super) fn press_rig(
        &mut self,
        pos: BlockPos,
        key: &str,
        remote: bool,
    ) -> Option<Option<String>> {
        let order = wanted(key)?;
        if remote {
            let order = order.clone();
            self.local.machine_cmds.push(MachineCmd {
                pos: [pos.x, pos.y, pos.z],
                kind: KIND_CONFIGURE,
                item: match order {
                    Order::Switch(on) => mw_play::switch_item(on),
                    Order::Lane(n) => mw_play::lane_item(n),
                    Order::Ship(spec) | Order::Launch(spec) | Order::Rail(spec) => spec,
                },
                count: 1,
            });
            return Some(None);
        }
        // 单机的站点设置已删：本机找不到这台设备，记为已不在。
        Some(Some(tr("desk.vui.station_gone")))
    }
}
