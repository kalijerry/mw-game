//! 从 `coords` 拆出：`local`、`new`、`origin` 等。

use super::*;

impl BlockPos {
    /// 区块内局部坐标。
    pub fn local(self) -> LocalPos {
        let m = coord(CHUNK_SIZE - 1);
        LocalPos::new((self.x & m) as u8, (self.y & m) as u8, (self.z & m) as u8)
    }
}

impl ChunkPos {
    /// 由三个区块坐标创建。
    pub const fn new(x: Coord, y: Coord, z: Coord) -> Self {
        Self { x, y, z }
    }

    /// 区块内 (0,0,0) 方块的世界坐标。
    pub fn origin(self) -> BlockPos {
        BlockPos::new(
            self.x << CHUNK_BITS,
            self.y << CHUNK_BITS,
            self.z << CHUNK_BITS,
        )
    }

    /// 平移 `d` 个区块得到的新坐标。
    pub fn offset(self, d: [i32; 3]) -> Self {
        Self::new(
            self.x + coord(d[0]),
            self.y + coord(d[1]),
            self.z + coord(d[2]),
        )
    }

    /// 朝 `face` 方向相邻的区块。
    pub fn neighbor(self, face: Face) -> Self {
        self.offset(face.normal())
    }

    /// 面、棱、角相邻的 26 个区块，按 y、z、x 升序。
    pub fn neighbors26(self) -> Vec<ChunkPos> {
        let mut v = Vec::with_capacity(26);
        for dy in -1..=1 {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    if (dx, dy, dz) != (0, 0, 0) {
                        v.push(ChunkPos::new(self.x + dx, self.y + dy, self.z + dz));
                    }
                }
            }
        }
        v
    }

    /// 两区块坐标差的平方和，用于按远近排序；远到溢出时封顶。
    pub fn dist_sq(self, other: ChunkPos) -> i64 {
        mw_coord::dist_sq([self.x, self.y, self.z], [other.x, other.y, other.z])
    }
}

impl LocalPos {
    /// 由三个区块内坐标创建；每轴须小于 16，调试构建中检查。
    pub fn new(x: u8, y: u8, z: u8) -> Self {
        debug_assert!(
            (x as i32) < CHUNK_SIZE && (y as i32) < CHUNK_SIZE && (z as i32) < CHUNK_SIZE
        );
        Self { x, y, z }
    }

    /// 线性下标，y 为最高位，便于逐层遍历。
    pub fn index(self) -> usize {
        ((self.y as usize) << (2 * CHUNK_BITS))
            | ((self.z as usize) << CHUNK_BITS)
            | self.x as usize
    }

    /// 由线性下标还原局部坐标，与 `index` 互逆。
    pub fn from_index(i: usize) -> Self {
        let m = CHUNK_SIZE as usize - 1;
        Self::new(
            (i & m) as u8,
            (i >> (2 * CHUNK_BITS)) as u8,
            ((i >> CHUNK_BITS) & m) as u8,
        )
    }
}
