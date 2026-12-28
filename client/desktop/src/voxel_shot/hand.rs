//! 截图里的第一人称手：`MW_HAND=torch` 让镜头拿着某样物品（写 `empty` 是空手）；
//! `MW_HAND_OFF` 给左手一样东西；
//! `MW_HAND_FILM=目录` 按固定脚本换东西、挥动、吃东西，逐帧存成 PNG 供拼成短片。

use crate::hand::{Hand, View};
use mw_graphics::Renderer;
use mw_items::ItemStack;
use mw_play::VoxelGame;
use mw_scene::scene::Frame;
use mw_scene::voxel::figure::Style;
use mw_scene::voxel::held::Input;
use std::path::Path;

/// 短片的帧率。
pub const FPS: f32 = 24.;

/// 短片里的一段：拿什么、多少秒、是否一直挥、是否在吃。
const SCRIPT: [(&str, f32, bool, bool); 8] = [
    ("empty", 0.8, false, false),
    ("empty", 0.7, true, false),
    ("torch", 1.2, false, false),
    ("iron_sword", 0.6, false, false),
    ("iron_sword", 1.0, true, false),
    ("stone", 1.0, false, false),
    ("stone", 0.6, true, false),
    ("bread", 1.6, false, true),
];

fn stack(game: &VoxelGame, key: &str) -> Result<Option<ItemStack>, String> {
    if key == "empty" {
        return Ok(None);
    }
    let id = game.items().id(key);
    id.map(|id| Some(ItemStack::new(id, 1)))
        .ok_or_else(|| format!("MW_HAND：没有物品 {key}"))
}

/// 按这一帧的镜头摆手。
pub fn place(
    hand: &mut Hand,
    gpu: &mut Renderer,
    game: &VoxelGame,
    frame: &Frame<'_>,
    outfit: (&str, Style),
    key: &str,
    input: Input,
) -> Result<(), String> {
    let view = View {
        outfit,
        held: stack(game, key)?,
        // `MW_HAND_OFF=torch` 让左手也拿一样。
        off: match std::env::var("MW_HAND_OFF") {
            Ok(key) => stack(game, &key)?,
            Err(_) => None,
        },
        items: game.items(),
        eye: frame.eye,
        forward: frame.forward,
        up: frame.up,
        aim: Some((frame.eye, frame.forward)),
        shown: true,
        input,
    };
    hand.update(gpu, game, view);
    Ok(())
}

/// 一张静态图里的手。
pub fn still(
    gpu: &mut Renderer,
    game: &VoxelGame,
    frame: &Frame<'_>,
    outfit: (&str, Style),
) -> Result<(), String> {
    let Ok(key) = std::env::var("MW_HAND") else {
        return Ok(());
    };
    // `MW_HAND_DRAW=1` 拍拉满弓的样子。
    let draw = std::env::var("MW_HAND_DRAW")
        .ok()
        .and_then(|v| v.parse().ok());
    let input = Input {
        dt: 1.,
        draw: draw.unwrap_or(0.),
        ..Input::default()
    };
    place(&mut Hand::loaded(), gpu, game, frame, outfit, &key, input)
}

/// 按脚本逐帧画进 `dir`。`draw` 用当前的手画一张。
pub fn film(
    gpu: &mut Renderer,
    game: &VoxelGame,
    frame: &Frame<'_>,
    outfit: (&str, Style),
    dir: &Path,
    mut draw: impl FnMut(&mut Renderer, &Path) -> Result<(), String>,
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut hand = Hand::loaded();
    if std::env::var("MW_HAND_OUTFITS").as_deref() == Ok("1") {
        return outfits(gpu, game, frame, dir, draw, &mut hand);
    }
    let mut index = 0;
    for (key, seconds, attack, eating) in SCRIPT {
        for _ in 0..(seconds * FPS).round() as u32 {
            let input = Input {
                attack,
                eating,
                dt: 1. / FPS,
                ..Input::default()
            };
            place(&mut hand, gpu, game, frame, outfit, key, input)?;
            draw(gpu, &dir.join(format!("{index:04}.png")))?;
            index += 1;
        }
    }
    Ok(())
}

/// 在同一帧、同一只手上切换形象。前三张空手冻结动作和日照，用默认款、换装、还原做对照。
fn outfits(
    gpu: &mut Renderer,
    game: &VoxelGame,
    frame: &Frame<'_>,
    dir: &Path,
    mut draw: impl FnMut(&mut Renderer, &Path) -> Result<(), String>,
    hand: &mut Hand,
) -> Result<(), String> {
    let custom = game
        .figure_book()
        .outfit("dawnwing")
        .ok_or("缺少曙翼巡航造型")?;
    for (name, id, style, item) in [
        ("smith-empty", "", Style::Smith, "empty"),
        ("dawnwing-empty", "dawnwing", custom.style, "empty"),
        ("smith-restored", "", Style::Smith, "empty"),
        ("dawnwing-stone", "dawnwing", custom.style, "stone"),
        ("ranger-sword", "", Style::Ranger, "iron_sword"),
        ("suit-bow", "", Style::Suit, "bow"),
        ("ranger-bread", "", Style::Ranger, "bread"),
    ] {
        let input = Input {
            dt: if item == "empty" { 0. } else { 0.05 },
            draw: if item == "bow" { 1. } else { 0. },
            eating: item == "bread",
            ..Input::default()
        };
        // 等换物的收手、抬手动作走完。换装本身不触发换物。
        for _ in 0..if item == "empty" { 1 } else { 12 } {
            place(hand, gpu, game, frame, (id, style), item, input)?;
        }
        draw(gpu, &dir.join(format!("{name}.png")))?;
    }
    Ok(())
}
