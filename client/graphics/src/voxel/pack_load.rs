//! Reads resource-pack directories and builds the tile array source.
//! Packs are stacked: a later pack overrides an earlier one by block and by
//! texture name; anything missing everywhere shows the error checker.
use super::compose::{missing, Image};
mod sized;
use mw_scene::voxel::resource::{BlockLook, FaceLook, Manifest, Tint};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

pub use sized::{load_dir, load_sized};
mod tint;

/// Largest tile size whose layers are doubled for leaf clumps.
const MAX_DOUBLED: u32 = 32;

/// Decoding threads, and the fewest files worth a thread of their own.
const MAX_DECODERS: usize = 8;
const MIN_SHARE: usize = 32;

pub struct Pack {
    pub manifest: Manifest,
    blocks: BTreeMap<String, BlockLook>,
    textures: HashMap<String, Image>,
    /// Surface maps by the name of their color texture.
    surfaces: HashMap<String, Image>,
    normals: HashMap<String, Image>,
    masks: BTreeSet<String>,
    colormaps: HashMap<String, Image>,
}

fn decode(path: &Path) -> Result<Image, String> {
    let err = |e: String| format!("{}：{e}", path.display());
    let file = fs::File::open(path).map_err(|e| err(e.to_string()))?;
    decode_reader(std::io::BufReader::new(file), None, &err)
}

/// 从内存字节解码 PNG 贴图；在分配像素缓冲前按 `max_side` 拦截异常尺寸。
pub fn decode_png(bytes: &[u8], max_side: u32) -> Result<Image, String> {
    let err = |e: String| e;
    decode_reader(std::io::Cursor::new(bytes), Some(max_side), &err)
}

fn decode_reader(
    reader: impl std::io::BufRead,
    max_side: Option<u32>,
    err: &dyn Fn(String) -> String,
) -> Result<Image, String> {
    let mut decoder = png::Decoder::new(reader);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| err(e.to_string()))?;
    let info = reader.info();
    if let Some(limit) = max_side {
        if info.width == 0 || info.height == 0 || info.width > limit || info.height > limit {
            return Err(err(format!(
                "图像尺寸 {}×{} 超出 1..={limit}",
                info.width, info.height
            )));
        }
    }
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| err(e.to_string()))?;
    let data = &buf[..info.buffer_size()];
    let px: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data
            .chunks(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => data
            .chunks(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err(err("调色板图像未展开".into())),
    };
    Image::new(info.width, info.height, px).ok_or_else(|| err("图像尺寸不符".into()))
}

/// 预览只读实际引用的颜色贴图，按正式读包的顺序优先取当前精度档。
/// 名字来自玩家包的图标表，只允许 block 或 item 目录下的单个文件。
pub fn preview_tile(dir: &Path, size: Option<u32>, key: &str) -> Result<Option<Image>, String> {
    let (folder, stem) = key
        .strip_prefix("item/")
        .map_or(("block", key), |name| ("item", name));
    if matches!(stem, "" | "." | "..") || stem.contains(['/', '\\', ':']) {
        return Err(format!("models/icons.json · texture 无效的贴图名 {key}"));
    }
    let rel = format!("textures/{folder}/{stem}.png");
    let tuned = size.map(|s| dir.join(format!("sizes/{s}")).join(&rel));
    for path in tuned.into_iter().chain([dir.join(rel)]) {
        let err = |e: std::io::Error| format!("{} · {e}", path.display());
        let real = match path.canonicalize() {
            Ok(real) => real,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(err(e)),
        };
        if !real.starts_with(dir.canonicalize().map_err(err)?) || !real.is_file() {
            return Err(format!("{} 须为包目录内的贴图文件", path.display()));
        }
        return decode(&real).map(Some);
    }
    Ok(None)
}

fn pngs_named(dir: &Path, prefix: &str) -> HashMap<String, Image> {
    let Ok(entries) = fs::read_dir(dir) else {
        return HashMap::new();
    };
    let files: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_name()?.to_str()?.strip_suffix(".png")?;
            Some((format!("{prefix}{name}"), path))
        })
        .collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    decode_all(files, threads.min(MAX_DECODERS))
}

/// Decodes `files` on up to `threads` threads. A file that does not decode is left out.
/// The result and the order of the reports do not depend on the thread count.
pub(super) fn decode_all(files: Vec<(String, PathBuf)>, threads: usize) -> HashMap<String, Image> {
    let per_thread = files.len().div_ceil(threads.max(1)).max(MIN_SHARE);
    let run = |share: &[(String, PathBuf)]| -> Vec<Result<Image, String>> {
        share.iter().map(|(_, path)| decode(path)).collect()
    };
    let decoded: Vec<Result<Image, String>> = if files.len() <= per_thread {
        run(&files)
    } else {
        std::thread::scope(|scope| {
            let workers: Vec<_> = files
                .chunks(per_thread)
                .map(|share| scope.spawn(move || run(share)))
                .collect();
            workers
                .into_iter()
                .flat_map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
                .collect()
        })
    };
    files
        .into_iter()
        .zip(decoded)
        .filter_map(|((name, _), image)| match image {
            Ok(image) => Some((name, image)),
            Err(msg) => {
                eprintln!("材质包：跳过 {msg}");
                None
            }
        })
        .collect()
}

/// Takes the surface maps out of `tiles`: `<tile>_m` next to a color tile `<tile>` of the same size.
fn take_surfaces(tiles: &mut HashMap<String, Image>) -> HashMap<String, Image> {
    let names: Vec<String> = tiles
        .keys()
        .filter_map(|name| name.strip_suffix("_m"))
        .filter(|tile| tiles.contains_key(*tile))
        .map(str::to_owned)
        .collect();
    names
        .into_iter()
        .filter_map(|tile| {
            let map = tiles.remove(&format!("{tile}_m"))?;
            let colour = &tiles[&tile];
            if (map.width, map.height) == (colour.width, colour.height) {
                return Some((tile, map));
            }
            eprintln!("材质包：{tile}_m 与颜色贴图尺寸不同，不使用");
            None
        })
        .collect()
}

/// Packs in override order, the last one wins.
pub struct PackStack {
    packs: Vec<Pack>,
    default_pack: Option<Pack>,
    /// 选定的精度，缺省取各包最大的。
    size: Option<u32>,
}

impl PackStack {
    pub fn new(packs: Vec<Pack>) -> Self {
        Self {
            packs,
            default_pack: None,
            size: None,
        }
    }

    /// 内置默认包：玩家包缺少 `item/` 图标时回退到这里。
    pub fn with_default_pack(mut self, pack: Pack) -> Self {
        self.default_pack = Some(pack);
        self
    }

    /// 按这个精度建层，贴图缩放到它。
    pub fn with_size(mut self, size: u32) -> Self {
        self.size = Some(size);
        self
    }

    pub fn block(&self, name: &str) -> Option<&BlockLook> {
        // 手放的矿和天然的长得一样。
        let name = name.strip_suffix(":placed").unwrap_or(name);
        self.packs.iter().rev().find_map(|p| p.blocks.get(name))
    }

    pub fn texture(&self, name: &str) -> Option<&Image> {
        let hit = self.packs.iter().rev().find_map(|p| p.textures.get(name));
        hit.or_else(|| {
            self.default_pack
                .as_ref()
                .filter(|_| name.starts_with("item/"))?
                .textures
                .get(name)
        })
    }

    /// The surface map drawn for the color texture in use. A pack that replaces the color
    /// alone does not get the map of a pack below it.
    pub fn surface(&self, name: &str) -> Option<&Image> {
        let owner = self
            .packs
            .iter()
            .rev()
            .find(|p| p.textures.contains_key(name));
        owner?.surfaces.get(name)
    }

    pub(super) fn normal_and_mask(&self, name: &str) -> (Option<&Image>, bool) {
        let owner = self
            .packs
            .iter()
            .rev()
            .find(|p| p.textures.contains_key(name));
        owner.map_or((None, false), |p| {
            (p.normals.get(name), p.masks.contains(name))
        })
    }

    /// Every block that is in effect.
    pub(super) fn looks(&self) -> impl Iterator<Item = &BlockLook> {
        let names: BTreeSet<&String> = self.packs.iter().flat_map(|p| p.blocks.keys()).collect();
        names.into_iter().filter_map(|n| self.block(n))
    }

    pub fn colormap(&self, name: &str) -> Option<&Image> {
        self.packs.iter().rev().find_map(|p| p.colormaps.get(name))
    }

    /// Layer size: the chosen or largest tile size. Leaf clumps and grass cover 2x2 blocks,
    /// so up to [`MAX_DOUBLED`] the layers double and texels keep their size in the world.
    pub fn tile_size(&self) -> u32 {
        let drawn = || self.packs.iter().map(|p| p.manifest.tile_size).max();
        let base = self.size.or_else(drawn).unwrap_or(16);
        let clumps = self
            .packs
            .iter()
            .any(|p| p.blocks.values().any(BlockLook::has_sheet));
        if clumps && base <= MAX_DOUBLED {
            base * 2
        } else {
            base
        }
    }
}
