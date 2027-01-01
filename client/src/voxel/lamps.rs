//! 区块里的灯：发光方块在哪里、多亮、什么颜色。随网格一起交给后端，给灯投影子和上色用。
use mw_world::{BlockAccess, BlockPos, BlockRegistry, ChunkPos, LocalPos};

mod panels;

/// 点光按边长这么多格的小块归拢。
const CELL: usize = 4;
/// 一个小块里不超过这么多个发光方块时各算一盏，再多就合成一盏：
/// 岩浆湖之类不会把清单撑爆，挨着的两支火把也不会合到中间的墙里。
const APART: usize = 2;

/// 嵌着的灯从中心往外挪多少格：刚好露出表面，照得到它嵌着的那面墙或地。
const OUT: f32 = 0.65;

/// 一盏灯。
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Lamp {
    /// 区块内局部坐标（相对所在区块的 (0, 0, 0) 角）。一般在方块中心；整格的灯嵌在墙里、地里时挪到露出来的那一面外边，见 `shown_sides`。
    pub at: [f32; 3],
    /// 光的颜色（显示编码），白色表示没有特意指定。
    pub color: [u8; 3],
    /// 发光强度，1 到 15，也是照得到的格数。
    pub level: u8,
    /// 嵌着的灯朝哪边亮，是个轴向单位向量；四周都亮的是零。
    pub side: [i8; 3],
    /// 发光面的格数，按 X、Y、Z 顺序略过法线轴。四面都亮的点光是 [0, 0]。
    pub panel: [u8; 2],
}

/// 区块 `pos` 里的灯。没有发光方块的区块只看一眼调色板。`world` 要带着相邻的区块。
pub fn lamps_in(world: &dyn BlockAccess, pos: ChunkPos, registry: &dyn BlockRegistry) -> Vec<Lamp> {
    let Some(chunk) = world.chunk_ref(pos) else {
        return Vec::new();
    };
    if !chunk.palette().iter().any(|&id| registry.emission(id) > 0) {
        return Vec::new();
    }
    let edge = 16 / CELL;
    let mut cells = vec![Vec::new(); edge * edge * edge];
    for i in 0..16usize.pow(3) {
        let [x, y, z] = [i % 16, i / 256, i / 16 % 16];
        let id = chunk.get(LocalPos::new(x as u8, y as u8, z as u8));
        let level = registry.emission(id);
        if level == 0 {
            continue;
        }
        let at = pos.origin().offset([x as i32, y as i32, z as i32]);
        let places = if registry.is_opaque(id) {
            shown_sides(world, at, registry)
        } else {
            vec![[0; 3]]
        };
        let cell = &mut cells[x / CELL + (z / CELL + y / CELL * edge) * edge];
        cell.extend(places.into_iter().map(|side| Lamp {
            at: [x, y, z].map(|v| v as f32 + 0.5),
            color: registry.emission_color(id),
            level,
            side,
            panel: [0; 2],
        }));
    }
    let mut lights = Vec::new();
    let mut panels = panels::Panels::default();
    for cell in cells {
        let start = lights.len();
        let mixed = cell.iter().any(|l| l.side == [0; 3]);
        for faces in cell.chunk_by(|a, b| a.at == b.at) {
            let mut lamp = faces[0];
            // 悬空的一片发光方块，中间上下两面露着、边缘四面都亮，仍按点光聚合。
            // 只认同面相邻且同色同亮的边缘，隔墙的火把不改变嵌灯的方向。
            if faces.len() == 2 && mixed && cell.iter().any(|l| free_edge(&lamp, l)) {
                lamp.side = [0; 3];
            }
            if lamp.side == [0; 3] {
                lights.push(lamp);
            } else {
                for &face in faces {
                    panels.add(face);
                }
            }
        }
        if lights.len() - start > APART {
            let lamp = merged(&lights[start..]);
            lights.truncate(start);
            lights.push(lamp);
        }
    }
    panels.append_to(&mut lights);
    lights
}

fn free_edge(lamp: &Lamp, other: &Lamp) -> bool {
    if other.side != [0; 3] || other.color != lamp.color || other.level != lamp.level {
        return false;
    }
    let delta = [0, 1, 2].map(|i| (other.at[i] - lamp.at[i]).abs());
    delta.iter().sum::<f32>() == 1. && (0..3).all(|i| lamp.side[i] == 0 || delta[i] == 0.)
}

/// 整格的灯 `at` 朝哪几边亮。六面里至少四面挡住才算嵌着，只朝露出来的那面；嵌在地板里、
/// 上下两面都露着的，两边各算一盏。摆在地上的灯四周都亮。
/// 拐角处优先保留沿墙面连续露出的一面，拆灯留下的孔不会把旁边一格的灯转向。
fn shown_sides(
    world: &dyn BlockAccess,
    at: BlockPos,
    registry: &dyn BlockRegistry,
) -> Vec<[i8; 3]> {
    const SIDES: [[i8; 3]; 6] = [
        [0, 1, 0],
        [0, -1, 0],
        [1, 0, 0],
        [-1, 0, 0],
        [0, 0, 1],
        [0, 0, -1],
    ];
    let shut = |side: &[i8; 3]| {
        let id = world.block(at.offset(side.map(i32::from)));
        id.is_some_and(|id| registry.is_opaque(id))
    };
    let open: Vec<_> = SIDES.into_iter().filter(|side| !shut(side)).collect();
    let backed = |side: [i8; 3]| {
        world
            .block(at.offset(side.map(|v| -i32::from(v))))
            .is_some_and(|id| registry.is_opaque(id) && registry.emission(id) == 0)
    };
    match open.as_slice() {
        [one, two] if *two == one.map(|v| -v) => open,
        [one, two] => {
            // 沿两面的交线各看左右一格。整面墙前是空的，朝缺口看两侧仍是灯。
            // 一样开阔时优先有实体背板的朝向，再沿用上面的方向顺序。
            let edge = (0..3).find(|&a| one[a] == 0 && two[a] == 0).unwrap();
            let score = |side: [i8; 3]| {
                let mut beside = side;
                beside[edge] = -1;
                let left = u8::from(!shut(&beside));
                beside[edge] = 1;
                let right = u8::from(!shut(&beside));
                (left + right, backed(side))
            };
            vec![if score(*two) > score(*one) {
                *two
            } else {
                *one
            }]
        }
        [one] => vec![*one],
        _ => vec![[0; 3]],
    }
}

/// 合成一盏：取最亮的那种，放在离平均位置最近的发光方块上，不会落进别的方块里。
fn merged(cell: &[Lamp]) -> Lamp {
    let middle = [0, 1, 2].map(|a| cell.iter().map(|l| l.at[a]).sum::<f32>() / cell.len() as f32);
    let away = |l: &Lamp| (0..3).map(|a| (l.at[a] - middle[a]).powi(2)).sum::<f32>();
    let brightest = cell.iter().map(|l| l.level).max().unwrap_or(0);
    cell.iter()
        .filter(|l| l.level == brightest)
        .min_by(|a, b| away(a).total_cmp(&away(b)))
        .copied()
        .expect("小块里至少有一盏灯")
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockDef, Chunk, Registry, World, AIR};

    fn lit(blocks: &[([i32; 3], &str)]) -> Vec<Lamp> {
        let mut r = Registry::new();
        r.register(BlockDef::solid("base:stone", 1)).unwrap();
        r.register(BlockDef {
            emission: 14,
            ..BlockDef::solid("base:torch", 2)
        })
        .unwrap();
        r.register(BlockDef {
            emission: 9,
            emission_color: [40, 255, 60],
            ..BlockDef::solid("base:green", 3)
        })
        .unwrap();
        let mut w = World::new();
        let pos = ChunkPos::new(-1, 2, 0);
        w.insert_chunk(pos, Chunk::filled(AIR));
        for &(at, name) in blocks {
            w.set_block(pos.origin().offset(at), r.lookup(name).unwrap());
        }
        lamps_in(&w, pos, &r)
    }

    #[test]
    fn lamps_carry_their_place_colour_and_level() {
        let found = lit(&[
            ([1, 2, 3], "base:torch"),
            ([9, 9, 9], "base:green"),
            ([5, 5, 5], "base:stone"),
        ]);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].at, found[0].level), ([1.5, 2.5, 3.5], 14));
        assert_eq!((found[1].color, found[1].level), ([40, 255, 60], 9));
        assert!(lit(&[([5, 5, 5], "base:stone")]).is_empty());
    }

    #[test]
    fn a_lamp_sunk_in_a_floor_shines_from_its_open_side() {
        // 四周和底下都是石头，只有顶面露着。
        let around = [[1, 0, 1], [0, 1, 1], [2, 1, 1], [1, 1, 0], [1, 1, 2]];
        let mut blocks: Vec<_> = around.map(|at| (at, "base:stone")).into();
        blocks.push(([1, 1, 1], "base:green"));
        assert_eq!(lit(&blocks)[0].at, [1.5, 1.5 + OUT, 1.5]);
        // 底下挖空了，两边各一盏。
        let hollow = lit(&blocks[1..])
            .iter()
            .map(|l| l.at[1])
            .collect::<Vec<_>>();
        assert_eq!(hollow, [1.5 - OUT, 1.5 + OUT]);
        // 摆在地上的不挪，顶上也盖住的也不挪。
        let stood = [([1, 0, 1], "base:stone"), ([1, 1, 1], "base:green")];
        assert_eq!(lit(&stood)[0].at, [1.5, 1.5, 1.5]);
        blocks.push(([1, 2, 1], "base:stone"));
        assert_eq!(lit(&blocks)[0].at, [1.5, 1.5, 1.5]);
    }

    #[test]
    fn a_pool_of_light_becomes_one_lamp_inside_the_pool() {
        let pool: Vec<_> = (0..16).map(|i| ([i % 4, 0, i / 4], "base:torch")).collect();
        let found = lit(&pool);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].at[1], 0.5);
        // 两支挨着的不合并。
        assert_eq!(lit(&pool[..2]).len(), 2);
    }
}
