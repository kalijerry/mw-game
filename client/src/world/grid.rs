use super::{BTreeMap, BTreeSet, Block, Cell, Face, Mode, VecDeque, World};

pub(super) fn inside([x, y, z]: Cell) -> bool {
    (-10..10).contains(&x) && (-3..11).contains(&y) && (-8..9).contains(&z)
}

pub(super) fn island(preset: bool) -> BTreeMap<Cell, Block> {
    use Block::*;
    let mut cells = BTreeMap::new();
    for x in -10..10 {
        for z in -8..9 {
            let floor = if (-7..7).contains(&x) && (-3..6).contains(&z) {
                Plate
            } else {
                Grass
            };
            cells.insert([x, -1, z], floor);
            cells.insert([x, -2, z], Rock);
            cells.insert([x, -3, z], Rock);
        }
    }
    if preset {
        for (x, block) in [
            (-4, Generator),
            (-3, Cable),
            (-2, Press),
            (-1, Pipe),
            (0, Pipe),
            (1, Assembler),
            (2, Pipe),
            (3, Pipe),
            (4, Warehouse),
        ] {
            cells.insert([x, 0, 0], block);
        }
        for x in -3..=1 {
            cells.insert([x, 0, -1], Cable);
        }
    }
    cells
}

// Keep the old path tie-break order. Conduit meshes use the same axis pairs.
const DIRECTIONS: [Face; 6] = [
    Face::Right,
    Face::Left,
    Face::Top,
    Face::Bottom,
    Face::Front,
    Face::Back,
];

// BFS only traverses the selected cable/pipe type. A machine can terminate
// a route but can't act as a relay or connect directly to another machine.
fn flood(
    world: &World,
    start: Option<Cell>,
    kind: Block,
    end: Option<Cell>,
) -> BTreeMap<Cell, Cell> {
    let mut parent = BTreeMap::new();
    let Some(origin) = start else { return parent };
    let mut queue = VecDeque::from([origin]);
    while let Some(cell) = queue.pop_front() {
        for face in DIRECTIONS {
            if cell == origin && !world.port(cell, kind, face).sends() {
                continue;
            }
            let next = face.neighbor(cell);
            if Some(next) == end
                && cell != origin
                && world.port(next, kind, face.opposite()).receives()
            {
                parent.insert(next, cell);
                return parent;
            }
            if world.blocks.get(&next) == Some(&kind) && !parent.contains_key(&next) {
                parent.insert(next, cell);
                queue.push_back(next);
            }
        }
    }
    parent
}

fn route(world: &World, from: Option<Cell>, to: Option<Cell>) -> Vec<Cell> {
    let Some(mut p) = to else { return vec![] };
    let parent = flood(world, from, Block::Pipe, to);
    if !parent.contains_key(&p) {
        return vec![];
    }
    let mut path = vec![p];
    while let Some(&prev) = parent.get(&p) {
        path.push(prev);
        p = prev;
    }
    path.reverse();
    path
}

impl World {
    // Connections show which side accepts the conduit. A closed port
    // disconnects the stub even when a separate route still carries cargo.
    pub(crate) fn conduit_joins(&self, cell: Cell, kind: Block) -> [bool; 6] {
        DIRECTIONS.map(|face| {
            let next = face.neighbor(cell);
            self.blocks.get(&next) == Some(&kind)
                || self.port(next, kind, face.opposite()) != Mode::Off
        })
    }

    pub(super) fn refresh_routes(&mut self) -> u32 {
        let find = |block| {
            self.blocks
                .iter()
                .find_map(|(&k, &b)| (b == block).then_some(k))
        };
        let generator = find(Block::Generator);
        let press = find(Block::Press);
        let assembler = find(Block::Assembler);
        let warehouse = find(Block::Warehouse);
        self.live = if self.power {
            flood(self, generator, Block::Cable, None)
                .into_keys()
                .collect()
        } else {
            BTreeSet::new()
        };
        self.transfer = route(self, press, assembler);
        self.output = route(self, assembler, warehouse);
        let wired = |pos: Option<Cell>| {
            pos.is_some_and(|p| {
                DIRECTIONS.iter().any(|&face| {
                    self.live.contains(&face.neighbor(p))
                        && self.port(p, Block::Cable, face).receives()
                })
            })
        };
        u32::from(wired(press))
            | (u32::from(wired(assembler)) << 1)
            | (u32::from(!self.transfer.is_empty()) << 2)
            | (u32::from(!self.output.is_empty()) << 3)
            | (u32::from(warehouse.is_some()) << 4)
    }
}
