//! 食材分类、菜肴模板组合规则、基础炊具工序表与餐品分档。

use serde::Deserialize;
use std::collections::BTreeSet;

/// 食物营养与模板槽位分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    /// 谷物。
    Grain,
    /// 果蔬。
    Produce,
    /// 肉蛋。
    MeatEgg,
    /// 奶制品。
    Dairy,
    /// 植物蛋白。
    PlantProtein,
}
impl Category {
    /// 物品定义里食物分组的写法。
    pub fn group_name(self) -> &'static str {
        match self {
            Category::Grain => "grain",
            Category::Produce => "produce",
            Category::MeatEgg => "meat_egg",
            Category::Dairy => "dairy",
            Category::PlantProtein => "plant_protein",
        }
    }
}
/// 计入营养均衡的四类食物，顺序对应 [`crate::Nutrients::vals`]。
pub const NUTRIENT_CATS: [Category; 4] = [
    Category::Grain,
    Category::Produce,
    Category::MeatEgg,
    Category::Dairy,
];

/// 可用于菜肴组合的食材定义。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Ingredient {
    /// 食材唯一物品标识（不含 `+`）。
    pub id: String,
    /// 组合菜名时使用的显示名。
    pub label: String,
    /// 所属食物分类；`None` 表示不计营养类别。
    pub category: Option<Category>,
    /// 单份基础饱足值。
    pub satiety: u32,
    /// 是否允许填入菜肴模板槽位。
    pub fillable: bool,
}
/// 菜肴模板槽位的食材分类匹配规则。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fill {
    /// 仅接受指定分类的食材。
    Cat(Category),
    /// 接受任意可入菜食材。
    Any,
}
/// 菜肴模板中的单个食材槽位。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Slot {
    /// 槽位接受的食材分类规则。
    pub fill: Fill,
    /// 最少放入份数。
    pub min: u8,
    /// 最多放入份数。
    pub max: u8,
}
/// 菜肴合成模板。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct DishTemplate {
    /// 模板唯一标识。
    pub key: String,
    /// 所需工序列表（至多 255 项）。
    pub processes: Vec<String>,
    /// 槽位定义列表。
    pub slots: Vec<Slot>,
    /// 全部槽位非空时的名称模板，用 `{i}` 替换第 `i` 个槽位。
    pub name: String,
    /// 存在空槽位时改用的名称模板。
    pub name_empty: Option<String>,
}
/// 从 JSON 加载的菜肴模板与食材总表。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct DishData {
    /// 全部菜肴模板。
    pub templates: Vec<DishTemplate>,
    /// 全部食材定义。
    pub ingredients: Vec<Ingredient>,
}
impl DishData {
    /// 解析并校验菜肴数据 JSON，拒绝非法食材标识、错误豆腐分类与无效模板。
    pub fn from_json(json: &str) -> Result<Self, String> {
        let data: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mut ids = BTreeSet::new();
        for i in &data.ingredients {
            if i.id.is_empty()
                || i.id.contains('+')
                || !ids.insert(&i.id)
                || (matches!(i.id.as_str(), "base:tofu" | "tofu")
                    && i.category != Some(Category::PlantProtein))
            {
                return Err(format!("invalid ingredient {}", i.id));
            }
        }
        let mut keys = BTreeSet::new();
        for t in &data.templates {
            if t.key.is_empty()
                || !keys.insert(&t.key)
                || t.slots.is_empty()
                || t.slots.iter().any(|s| s.min > s.max)
                || t.processes.len() > 255
                || t.processes
                    .iter()
                    .any(|p| matches!(p.as_str(), "磨" | "搅" | "晾"))
            {
                return Err(format!("invalid dish template {}", t.key));
            }
        }
        Ok(data)
    }
}
/// 合成后的菜肴结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dish {
    /// 由模板键与去重排序后的食材标识以 `+` 拼接而成的菜肴键。
    pub key: String,
    /// 来源模板键。
    pub template: String,
    /// 替换槽位占位符后的显示名。
    pub name: String,
    /// 按食材总饱足值与工序数算出的基础饱足值。
    pub base_satiety: u32,
    /// 去重排序后的营养分类列表。
    pub categories: Vec<Category>,
    /// 工序数量（上限 255）。
    pub process_count: u8,
}
/// 菜肴组合失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComposeError {
    /// 指定食材不允许填入槽位。
    NotFillable(String),
    /// 槽位数量或某槽位的食材份数不满足模板要求。
    SlotCount {
        /// 出错的槽位索引。
        slot: usize,
        /// 实际传入的份数（上限 255）。
        got: u8,
    },
    /// 指定槽位的食材分类与模板要求不符。
    WrongCategory {
        /// 出错的槽位索引。
        slot: usize,
        /// 不符要求的食材标识。
        id: String,
    },
}

/// 按食材饱足总和与工序数计算菜肴基础饱足值，每道工序提高 15%（向下取整，封顶 `u32::MAX`）。
pub fn dish_satiety(sum: u32, process_count: u8) -> u32 {
    (u64::from(sum) * (100 + 15 * u64::from(process_count)) / 100).min(u64::from(u32::MAX)) as u32
}

/// 按模板与各槽位选定食材合成一道菜肴。
pub fn compose(t: &DishTemplate, picks: &[Vec<&Ingredient>]) -> Result<Dish, ComposeError> {
    let mut ids = BTreeSet::new();
    let mut categories = BTreeSet::new();
    let mut labels = Vec::new();
    let mut total = 0u32;
    if picks.len() != t.slots.len() {
        let slot = picks.len().min(t.slots.len());
        return Err(ComposeError::SlotCount {
            slot,
            got: picks.get(slot).map_or(0, |p| p.len().min(255) as u8),
        });
    }
    for (slot, (def, values)) in t.slots.iter().zip(picks).enumerate() {
        if !(usize::from(def.min)..=usize::from(def.max)).contains(&values.len()) {
            return Err(ComposeError::SlotCount {
                slot,
                got: values.len().min(255) as u8,
            });
        }
        let mut seen = BTreeSet::new();
        let mut label = String::new();
        for v in values {
            if !v.fillable {
                return Err(ComposeError::NotFillable(v.id.clone()));
            }
            if matches!(def.fill,Fill::Cat(cat) if v.category!=Some(cat)) {
                return Err(ComposeError::WrongCategory {
                    slot,
                    id: v.id.clone(),
                });
            }
            total = total.saturating_add(v.satiety);
            ids.insert(v.id.as_str());
            categories.extend(v.category);
            if seen.insert(&v.label) {
                label.push_str(&v.label);
            }
        }
        labels.push(label);
    }
    let mut name = if picks.iter().any(Vec::is_empty) {
        t.name_empty.as_ref().unwrap_or(&t.name).clone()
    } else {
        t.name.clone()
    };
    for (i, label) in labels.iter().enumerate() {
        name = name.replace(&format!("{{{i}}}"), label);
    }
    let key = format!(
        "{}:{}",
        t.key,
        ids.into_iter().collect::<Vec<_>>().join("+")
    );
    let process_count = t.processes.len().min(255) as u8;
    Ok(Dish {
        key,
        template: t.key.clone(),
        name,
        base_satiety: dish_satiety(total, process_count),
        categories: categories.into_iter().collect(),
        process_count,
    })
}

/// 返回模板所需但给定工序集合尚缺少的工序。
pub fn missing_processes(t: &DishTemplate, have: &BTreeSet<String>) -> Vec<String> {
    t.processes
        .iter()
        .filter(|p| !have.contains(*p))
        .cloned()
        .collect()
}

/// 基础炊具与设备提供的工序映射表。
pub const PROVIDES: &[(&str, &[&str])] = &[
    ("base:cookware_board", &["切"]),
    ("base:cookware_clay_pot", &["煮"]),
    ("base:cookware_pan", &["煎"]),
    ("base:cookware_earth_oven", &["烤"]),
    ("base:cookware_juicer", &["榨"]),
    ("base:cookware_ferment_jar", &["发酵"]),
    ("base:stove_electric_t1", &["煮", "煎", "烤"]),
    ("base:cookware_steamer", &["蒸"]),
    ("base:cookware_icebox", &["冻"]),
];
/// 按基础饱足值划分的餐品份量档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MealClass {
    /// 小食（`0..=2`）。
    Snack,
    /// 轻食（`3..=5`）。
    Light,
    /// 正餐（`6..=9`）。
    Meal,
    /// 大餐（`>= 10`）。
    Feast,
}
/// 返回基础饱足值对应的餐品档位及进食时长（毫秒）。
pub fn meal_class(base_satiety: u32) -> (MealClass, u32) {
    match base_satiety {
        0..=2 => (MealClass::Snack, 800),
        3..=5 => (MealClass::Light, 1200),
        6..=9 => (MealClass::Meal, 1600),
        _ => (MealClass::Feast, 2400),
    }
}
