//! 方块编号与注册表。编号只在一个世界的存档内稳定，存档应保存名称表。

use std::collections::HashMap;

/// 方块编号，0 恒为空气。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockId(pub u16);

pub const AIR: BlockId = BlockId(0);

/// 方块的静态属性。纹理只是逻辑槽位编号，由渲染器映射到图集。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockDef {
    /// 稳定的内部名称，如 `base:stone`。
    pub name: String,
    /// 参与碰撞与选中。
    pub solid: bool,
    /// 完全遮挡相邻面。
    pub opaque: bool,
    /// 是否生成可见网格。
    pub visible: bool,
    /// 六个面的纹理槽位，顺序同 [`crate::Face::ALL`]。
    pub textures: [u16; 6],
}

impl BlockDef {
    /// 实心不透明方块，六面同一纹理。
    pub fn solid(name: &str, texture: u16) -> Self {
        Self {
            name: name.into(),
            solid: true,
            opaque: true,
            visible: true,
            textures: [texture; 6],
        }
    }
}

/// 只读的方块属性查询。其他模块只依赖这个接口。
pub trait BlockRegistry {
    fn def(&self, id: BlockId) -> Option<&BlockDef>;
    fn lookup(&self, name: &str) -> Option<BlockId>;
    fn len(&self) -> usize;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// 未登记的编号按空气处理。
    fn is_opaque(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.opaque)
    }
    fn is_solid(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.solid)
    }
    fn is_visible(&self, id: BlockId) -> bool {
        self.def(id).is_some_and(|d| d.visible)
    }
}

/// 默认注册表。创建时已含空气。
pub struct Registry {
    defs: Vec<BlockDef>,
    names: HashMap<String, BlockId>,
}

impl Default for Registry {
    fn default() -> Self {
        Self::new()
    }
}

impl Registry {
    pub fn new() -> Self {
        let air = BlockDef {
            name: "base:air".into(),
            solid: false,
            opaque: false,
            visible: false,
            textures: [0; 6],
        };
        let mut r = Self {
            defs: Vec::new(),
            names: HashMap::new(),
        };
        r.register(air).expect("空气必须能登记");
        r
    }

    /// 登记新方块。名称重复或编号用尽时返回错误。
    pub fn register(&mut self, def: BlockDef) -> Result<BlockId, String> {
        if self.names.contains_key(&def.name) {
            return Err(format!("方块名称重复：{}", def.name));
        }
        let id = u16::try_from(self.defs.len()).map_err(|_| "方块编号已用尽".to_string())?;
        let id = BlockId(id);
        self.names.insert(def.name.clone(), id);
        self.defs.push(def);
        Ok(id)
    }
}

impl BlockRegistry for Registry {
    fn def(&self, id: BlockId) -> Option<&BlockDef> {
        self.defs.get(id.0 as usize)
    }
    fn lookup(&self, name: &str) -> Option<BlockId> {
        self.names.get(name).copied()
    }
    fn len(&self) -> usize {
        self.defs.len()
    }
}
