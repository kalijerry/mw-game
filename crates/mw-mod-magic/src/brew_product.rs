//! 一锅药出哪种瓶：修饰决定瓶型，加错了得浊液。
//!
//! 延时出长效瓶，扩散出喷洒瓶，增强出强效瓶。一锅只能走一种；浓缩要最后加，加过浓缩再加
//! 这三种就坏了。明视、巧手药剂游戏里还喝不了，不分瓶型；水息、耐热没有可增强的数值。

/// 熬坏的一锅。倒出来是浊液，可以在工作台回收。
pub(crate) const DREGS: &str = "base:brew_dregs";

/// 全部可能出的东西。前八个与基料同序；序号进存档。
pub(crate) const PRODUCTS: [&str; 25] = [
    "base:potion_swift",
    "base:potion_light",
    "base:potion_hardy",
    "base:potion_keen",
    "base:potion_deft",
    "base:potion_breath",
    "base:potion_heat",
    "base:potion_forage",
    DREGS,
    "base:potion_light_long",
    "base:potion_swift_long",
    "base:potion_hardy_long",
    "base:potion_breath_long",
    "base:potion_heat_long",
    "base:potion_forage_long",
    "base:potion_light_splash",
    "base:potion_swift_splash",
    "base:potion_hardy_splash",
    "base:potion_breath_splash",
    "base:potion_heat_splash",
    "base:potion_forage_splash",
    "base:potion_light_strong",
    "base:potion_swift_strong",
    "base:potion_hardy_strong",
    "base:potion_forage_strong",
];

/// 瓶型后缀，下标是修饰在站点修饰表里的编号（延时、增强、扩散）。
const FORMS: [&str; 3] = ["long", "strong", "splash"];
/// 浓缩在站点修饰表里的编号。
const CONCENTRATE: usize = 3;
/// 游戏里喝不了、不分瓶型的基料编号（明视、巧手）。
const PLAIN_ONLY: [usize; 2] = [3, 4];

/// 按基料编号和投料顺序算出 [`PRODUCTS`] 里的序号。
pub(crate) fn product(base: usize, mods: &[usize]) -> usize {
    let dregs = PRODUCTS.iter().position(|&p| p == DREGS).unwrap_or(0);
    let concentrated = mods.iter().position(|&m| m == CONCENTRATE);
    let late = concentrated.is_some_and(|at| mods[at + 1..].iter().any(|&m| m < CONCENTRATE));
    let mut forms: Vec<usize> = mods.iter().copied().filter(|&m| m < CONCENTRATE).collect();
    forms.sort_unstable();
    forms.dedup();
    if late || forms.len() > 1 {
        return dregs;
    }
    let Some(&form) = forms.first() else {
        return base;
    };
    if PLAIN_ONLY.contains(&base) {
        return base;
    }
    let want = format!("{}_{}", PRODUCTS[base], FORMS[form]);
    PRODUCTS.iter().position(|&p| p == want).unwrap_or(dregs)
}
