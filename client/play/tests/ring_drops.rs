//! 大环上的掉落物：扔出去的、挖下来的都落到环面上，跟着环转，走过去能捡起来；存档重开还在。
use glam::Vec3;
use mw_items::{ItemId, ItemRegistry, ItemStack, PlayerInv};
use mw_mod_drops::ItemDrop;
use mw_play::{default_items, Mode, RingPlan, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_space_store::SpaceKey;
use mw_stream::StreamConfig;
use mw_world::BlockRegistry;
use std::path::{Path, PathBuf};

const CENTER: [f64; 3] = [0.5, 400.0, 0.5];
/// 环心到内侧环面多远，留出落脚的余地。
const DECK: f32 = 66.0;

struct Site {
    game: VoxelGame,
    items: ItemRegistry,
    inv: PlayerInv,
    key: SpaceKey,
    dir: PathBuf,
}

fn open(dir: &Path) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open(Some(dir.to_path_buf()), 2026, cfg).unwrap()
}

fn idle() -> FrameInput {
    FrameInput::default()
}

impl Site {
    /// 从环心朝 `way` 走到头，站在那里的内侧环面上，低头看着前面不远处。
    fn new(name: &str, way: Vec3) -> Self {
        let dir = std::env::temp_dir().join(format!("mw-ring-drops-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (items, _) = default_items().unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut game = open(&dir);
        let rock = game.registry().lookup("base:stone").unwrap();
        let plan = RingPlan {
            center: CENTER,
            heading: 0.0,
            lap_seconds: 240.0,
            skin: [rock; 3],
        };
        let key = game.spawn_ring(&plan).unwrap();
        game.teleport(Vec3::from(CENTER.map(|v| v as f32)) + way * DECK);
        let mut site = Self {
            game,
            items,
            inv,
            key,
            dir,
        };
        for _ in 0..1500 {
            site.run(&idle(), 1);
            if !site.game.teleporting() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        site.run(&idle(), 240);
        assert_eq!(site.game.on_space().map(|s| s.0), Some(key));
        site
    }

    fn run(&mut self, input: &FrameInput, frames: u32) {
        for _ in 0..frames {
            let mut s = Survival {
                inv: &mut self.inv,
                items: &self.items,
                mode: Mode::Survival,
            };
            self.game.frame_with(input, 1.0 / 60.0, &mut s);
        }
    }

    fn feet(&self) -> Vec3 {
        self.game.on_space().unwrap().1
    }

    fn throw(&mut self, item: ItemId) {
        self.inv.inv.set(0, Some(ItemStack::new(item, 1)));
        let s = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: Mode::Survival,
        };
        assert!(self.game.queue_throw_held(&s, false));
    }

    fn only(&self) -> ItemDrop {
        let all: Vec<_> = self.game.loose_items().copied().collect();
        assert_eq!(all.len(), 1, "{all:?}");
        all[0]
    }

    /// 格子坐标里从人到那一堆的水平方向，绕一圈的写法已换成最近的。
    fn toward(&self, drop: &ItemDrop) -> Vec3 {
        let near = self
            .game
            .deck_near(self.key.0, self.feet(), drop.pos.into());
        (near - self.feet()) * Vec3::new(1.0, 0.0, 1.0)
    }

    fn has(&self, item: ItemId) -> u32 {
        self.inv.inv.count(item)
    }
}

impl Drop for Site {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_thrown_item_lands_ahead_on_the_deck_and_is_picked_up_by_walking_there() {
    for (name, way) in [("bottom", Vec3::NEG_Y), ("side", Vec3::X), ("top", Vec3::Y)] {
        let mut site = Site::new(name, way);
        let item = site.items.id("stone").unwrap();
        site.throw(item);
        site.run(&idle(), 150);
        let drop = site.only();
        assert_eq!(drop.space, Some(site.key.0), "{name}");
        assert!(
            (drop.pos[1] - site.feet().y - 0.125).abs() < 0.4,
            "{name} {drop:?}"
        );
        assert_eq!(site.has(item), 0, "{name}");
        let gap = site.toward(&drop);
        assert!(
            gap.length() > 1.5 && gap.length() < 7.0,
            "{name} {gap} {drop:?}"
        );

        // 画出来的样子：底面朝环面，头顶朝环心，位置就在人前面。
        let (at, turn) = site.game.drop_spot(&drop).unwrap();
        let to_core = (Vec3::from(CENTER.map(|v| v as f32)) - at) * Vec3::new(1.0, 1.0, 0.0);
        assert!(
            (turn * Vec3::Y).dot(to_core.normalize()) > 0.99,
            "{name} {turn}"
        );
        let look = &site.game.drop_instances()[0];
        assert_eq!((look.pos, look.turn), (at.to_array(), turn.to_array()));
        assert!((at - site.game.stance().feet).length() < 7.5, "{name}");

        // 环转了一段，东西还在人前面同一处。
        site.run(&idle(), 300);
        let later = site.only();
        assert_eq!(later.pos, drop.pos, "{name}");
        let (moved, _) = site.game.drop_spot(&later).unwrap();
        assert!(
            (moved - at).length() > 5.0,
            "{name} 环没带着它走 {at} {moved}"
        );

        // 朝着它走，走到就捡起来。
        let ahead = FrameInput {
            movement: MoveInput {
                forward: 1.0,
                ..MoveInput::default()
            },
            ..idle()
        };
        for _ in 0..240 {
            if site.has(item) > 0 {
                break;
            }
            site.run(&ahead, 1);
        }
        assert_eq!(site.has(item), 1, "{name} 没捡起来");
        assert_eq!(site.game.loose_items().count(), 0, "{name}");
    }
}

#[test]
fn a_dug_block_drops_in_its_hole_and_survives_saving_and_the_ring_going_away() {
    let mut site = Site::new("dig", Vec3::Y);
    let pick = site.items.id("iron_pick").unwrap();
    site.inv.inv.set(0, Some(ItemStack::new(pick, 1)));
    let look = FrameInput {
        mouse_delta: glam::Vec2::new(0.0, 380.0),
        ..idle()
    };
    site.run(&look, 1);
    let dig = FrameInput {
        attack_held: true,
        ..idle()
    };
    for _ in 0..600 {
        site.run(&dig, 1);
        if site.game.loose_items().count() > 0 {
            break;
        }
    }
    let drop = site.only();
    assert_eq!(site.has(ItemId(drop.item)), 0, "先落在地上，不直接进背包");
    site.run(&idle(), 20);
    let rest = site.only();
    assert_eq!(rest.space, Some(site.key.0));
    assert!(rest.pos[1] < 0.3, "{rest:?}");

    site.game.save().unwrap();
    // 旧的先关掉，存档目录才让出来。
    site.game = VoxelGame::open(None, 2026, StreamConfig::default()).unwrap();
    site.game = open(&site.dir);
    let kept = site.only();
    assert_eq!((kept.space, kept.item), (Some(site.key.0), drop.item));

    let (at, _) = site.game.drop_spot(&site.only()).unwrap();
    assert_eq!(site.game.clear_rings(), 1);
    let freed = site.only();
    assert_eq!(freed.space, None);
    assert!((Vec3::from(freed.pos) - at).length() < 0.01);
    for _ in 0..600 {
        site.run(&idle(), 1);
        if site.only().pos[1] < at.y - 1.0 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("环没了还悬着：{:?}", site.only());
}
