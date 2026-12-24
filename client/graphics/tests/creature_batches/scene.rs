//! 一片水陆和一群正在走动的生物。
use mw_graphics::voxel::surface::Surface;
use mw_graphics::voxel::textures::TileSet;
use mw_scene::voxel::actor_anim::ActorAnim;
use mw_scene::voxel::actor_mesh::ActorDraw;
use mw_scene::voxel::actor_tip::Tip;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::creature::{CreatureBook, CreatureSkin};
use mw_scene::voxel::glow::Glow;
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, MeshPart};

const BOOK: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/packs/default/models/creatures.json"
));
const GROUND: u16 = 7;
const MIRROR: u16 = 8;

/// 1 到 6 是生物的贴图，5 号带孔，7 是地面，8 是光滑的金属。
pub fn tiles() -> TileSet {
    let mut set = TileSet::placeholder(9);
    let texels = (set.size * set.size) as usize;
    let colours = [
        [190, 120, 60],
        [230, 220, 200],
        [90, 140, 200],
        [50, 40, 40],
        [200, 60, 160],
        [240, 230, 60],
    ];
    for (layer, [r, g, b]) in set.layers[1..].iter_mut().zip(colours) {
        *layer = [r, g, b, 255].repeat(texels);
    }
    for (k, texel) in set.layers[5].chunks_exact_mut(4).enumerate() {
        texel[3] = if k % 16 / 4 % 2 == 0 { 255 } else { 0 };
    }
    let map = [245, 255, 0, 128].repeat(texels);
    set.surfaces = vec![Surface::default(); 9];
    set.surfaces[usize::from(MIRROR)] = Surface::new(Some(map), 1, 1, Glow::default());
    set
}

fn quad(corners: [[f32; 3]; 4], normal: u8, tile: u16, flags: u8) -> MeshPart {
    let vertex = |pos| ChunkVertex {
        pos,
        normal,
        u: 0,
        v: 0,
        tile,
        block_light: 0,
        sky_light: 255,
        ao: 0,
        flags,
    };
    MeshPart {
        vertices: corners.map(vertex).to_vec(),
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

fn sheet(y: f32, tile: u16, flags: u8) -> MeshPart {
    let corners = [[0., y, 0.], [0., y, 16.], [16., y, 16.], [16., y, 0.]];
    quad(corners, 2, tile, flags)
}

/// 三块平地、一块水塘，远端立着一面镜子。
pub fn land(x: i64) -> Vec<ChunkMesh> {
    let chunk = |dx, dz, opaque, translucent| ChunkMesh {
        key: [x / 16 + dx, 0, dz],
        revision: 1,
        opaque,
        translucent,
        ..Default::default()
    };
    let wall = [
        [16., 0., 12.],
        [0., 0., 12.],
        [0., 12., 12.],
        [16., 12., 12.],
    ];
    vec![
        chunk(0, 0, sheet(1., GROUND, 0), MeshPart::default()),
        chunk(1, 0, sheet(1., GROUND, 0), MeshPart::default()),
        chunk(-1, 0, sheet(1., GROUND, 0), MeshPart::default()),
        chunk(
            0,
            -1,
            sheet(0.2, GROUND, 0),
            sheet(1., GROUND, flags::LIQUID | flags::FINE_UV),
        ),
        chunk(0, 1, quad(wall, 5, MIRROR, 0), MeshPart::default()),
    ]
}

/// 第 `step` 帧的一群：各种动作都有，每帧都在走。
pub fn crowd(x: i64, step: u32) -> Vec<ActorDraw> {
    let (book, _) = CreatureBook::parse(BOOK);
    let kinds = [
        "work_hound",
        "giraffe",
        "wolf",
        "crane",
        "tiger",
        "elephant",
        "fox",
        "goose",
        "crab",
    ];
    let t = step as f32;
    let up = Tip::default();
    let fall = Tip {
        roll: 1.3,
        sink: 0.05,
        shrink: 0.1,
        ..up
    };
    let lunge = Tip { lean: 0.35, ..up };
    let made = kinds.iter().enumerate().map(|(i, key)| {
        let kind_name = format!("base:fauna_{key}");
        let species = book.species_of(&kind_name).expect("种类");
        let (tip, hurt, down) = match i {
            2 => (fall, 1., false),
            3 => (lunge, 0., false),
            4 => (up, 0.5, false),
            6 => (up, 0., true),
            _ => (up, 0., false),
        };
        let walk = f64::from(step % 16) * 0.06;
        let k = i as f64;
        ActorDraw {
            actor: ActorRenderInstance {
                id: 100 + i as u64,
                kind_name,
                pos: [
                    x as f64 + 1.5 + k * 1.9 + walk,
                    1.,
                    1.5 + (i % 3) as f64 * 3.,
                ],
                yaw: 0.,
                tilt: if i == 7 { [0.2, 0.3] } else { [0.; 2] },
                half_width: 0.5,
                height: 1.,
            },
            tile: 0,
            eye_tile: 0,
            skin: None,
            creature: Some(CreatureSkin {
                species,
                tiles: [1, 2, 3, 4, 5, 6],
                down,
                model: book.get(species),
            }),
            arrow: None,
            tip,
            anim: ActorAnim {
                leg: (t * 0.4 + i as f32).sin() * 0.6,
                head_yaw: 0.4,
                head_pitch: 0.2,
                yaw: Some(0.5 + i as f32 * 1.1 + t * 0.03),
                clock: t * 0.05 + i as f32,
                ..Default::default()
            },
            block_light: 60,
            sky_light: 255,
            hurt,
        }
    });
    made.collect()
}
