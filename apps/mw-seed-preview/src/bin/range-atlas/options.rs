//! 离线图集的采样窗口与地形调参，所有参数仍由地形包规则校验。
use mw_world::{Coord, HORIZONTAL_LIMIT};
use mw_worldgen::landscape::{self, Definition};
use std::{collections::BTreeMap, env, fs, io::Read, path::PathBuf, str::FromStr};

const HELP: &str = "range-atlas  山海大陆离线图集
    --seed 42  --out atlas  --x 2200  --z 1400  --side 512  --step 16
    --preset ranges:presets/grand   选择内置预设，也可选 grand_smooth 或 grand_basic 的完整标识
    --input definition.json   读取已展开的地形快照，与 --preset 互斥
    --recipe ranges:continents/crest   只修改这一项，省略则修改全部大陆
    --sea 高度  --warp 海岸扭曲百分比
    --size 直径  --relief 起伏  --spacing 山脊间距  --snow-line 雪线相对高度
    --rain 降水百分比  --erosion 侵蚀百分比  --vegetation 植被密度百分比
    --side 图宽（64 至 1536 像素） --step 步长（1 至 64 格）
    中心为世界坐标 x、z，向右为 x 增大方向，向下为 z 增大方向。";

pub struct Options {
    pub seed: i64,
    pub def: Definition,
    pub side: usize,
    pub step: Coord,
    pub x: Coord,
    pub z: Coord,
    pub out: PathBuf,
}

type Flags = BTreeMap<String, String>;

fn number<T: FromStr>(flags: &mut Flags, key: &str) -> Result<Option<T>, String> {
    flags
        .remove(key)
        .map(|v| v.parse().map_err(|_| format!("{key} 需要整数，收到 {v}")))
        .transpose()
}

fn tune(flags: &mut Flags) -> Result<Definition, String> {
    let mut def = if let Some(path) = flags.remove("--input") {
        if flags.contains_key("--preset") {
            return Err("--input 与 --preset 不能同时使用".into());
        }
        let mut bytes = Vec::new();
        fs::File::open(&path)
            .and_then(|file| {
                file.take(landscape::MAX_FILE_BYTES as u64 + 1)
                    .read_to_end(&mut bytes)
            })
            .map_err(|e| format!("{path} {e}"))?;
        Definition::decode(&bytes)?
    } else if let Some(id) = flags.remove("--preset") {
        let mut catalog = landscape::Catalog::default();
        catalog.load("ranges", &Default::default(), landscape::builtin_files())?;
        catalog
            .into_definitions()
            .into_iter()
            .find(|d| d.id == id)
            .ok_or_else(|| format!("--preset 找不到 {id}"))?
    } else {
        landscape::builtin()
    };
    def.sea = number(flags, "--sea")?.unwrap_or(def.sea);
    def.coast_warp = number(flags, "--warp")?.unwrap_or(def.coast_warp);
    let selected = flags.remove("--recipe");
    let size = number(flags, "--size")?;
    let relief = number(flags, "--relief")?;
    let spacing = number(flags, "--spacing")?;
    let snow = number(flags, "--snow-line")?;
    let rain = number(flags, "--rain")?;
    let erosion = number(flags, "--erosion")?;
    let vegetation = number(flags, "--vegetation")?;
    let mut matched = false;
    for r in &mut def.recipes {
        if selected.as_ref().is_some_and(|v| v != &r.id) {
            continue;
        }
        matched = true;
        r.size = size.unwrap_or(r.size);
        r.relief = relief.unwrap_or(r.relief);
        r.spacing = spacing.unwrap_or(r.spacing);
        r.snow_line = snow.unwrap_or(r.snow_line);
        r.rain = rain.unwrap_or(r.rain);
        r.erosion = erosion.unwrap_or(r.erosion);
        r.vegetation = vegetation.unwrap_or(r.vegetation);
    }
    if !matched {
        return Err(format!("--recipe 找不到 {}", selected.unwrap_or_default()));
    }
    def.validate()?;
    Ok(def)
}

impl Options {
    pub fn parse() -> Result<Option<Self>, String> {
        let mut flags = Flags::new();
        let mut args = env::args().skip(1);
        while let Some(key) = args.next() {
            if matches!(key.as_str(), "--help" | "-h") {
                println!("{HELP}");
                return Ok(None);
            }
            let value = args
                .next()
                .filter(|s| !s.starts_with("--"))
                .ok_or_else(|| format!("{key} 缺值"))?;
            if flags.insert(key.clone(), value).is_some() {
                return Err(format!("{key} 重复"));
            }
        }
        let def = tune(&mut flags)?;
        let seed = number(&mut flags, "--seed")?.unwrap_or(42);
        let side = number(&mut flags, "--side")?.unwrap_or(512);
        let step = number(&mut flags, "--step")?.unwrap_or(16);
        let x: Coord = number(&mut flags, "--x")?.unwrap_or(2200);
        let z: Coord = number(&mut flags, "--z")?.unwrap_or(1400);
        let out = flags
            .remove("--out")
            .map_or_else(|| PathBuf::from("atlas"), PathBuf::from);
        if let Some(key) = flags.keys().next() {
            return Err(format!("未知参数 {key}，用 --help 查询"));
        }
        if !(64..=1536).contains(&side) || !(1..=64).contains(&step) {
            return Err("--side 应为 64 至 1536，--step 应为 1 至 64".into());
        }
        let radius = side as Coord / 2 * step;
        if [x, z]
            .iter()
            .any(|v| v.unsigned_abs() > (HORIZONTAL_LIMIT - radius - 1) as u64)
        {
            return Err("预览超出水平世界范围".into());
        }
        Ok(Some(Self {
            seed,
            def,
            side,
            step,
            x,
            z,
            out,
        }))
    }

    pub fn point(&self, index: usize) -> (Coord, Coord) {
        let offset = |u: usize| (u as Coord - self.side as Coord / 2) * self.step;
        (
            self.x + offset(index % self.side),
            self.z + offset(index / self.side),
        )
    }
}
