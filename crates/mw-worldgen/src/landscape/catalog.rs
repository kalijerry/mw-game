//! 按包依赖顺序装配，包内固定按调色板、生态、大陆、预设逐层解析。
use super::{validate, Coord, Definition, Recipe, Shape, MAX_FILE_BYTES};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Blocks {
    version: u32,
    surface: String,
    rock: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Biome {
    version: u32,
    rain: u32,
    snow_line: Coord,
    vegetation: u32,
    palette: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Continent {
    version: u32,
    shape: Shape,
    size: Coord,
    relief: Coord,
    erosion: u32,
    spacing: Coord,
    biome: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    id: String,
    weight: u32,
}

fn default_sea() -> Coord {
    62
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Preset {
    version: u32,
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    surface_mode: super::SurfaceMode,
    #[serde(default)]
    settlements: bool,
    #[serde(default = "default_sea")]
    sea: Coord,
    #[serde(default)]
    coast_warp: u32,
    #[serde(default)]
    hydrology_version: u8,
    #[serde(default)]
    ecology_version: u8,
    continents: Vec<Choice>,
}

/// 一次数据包事务中的临时目录。任意文件出错，宿主丢弃本批目录。
#[derive(Default)]
pub struct Catalog {
    palettes: BTreeMap<String, Blocks>,
    biomes: BTreeMap<String, Biome>,
    continents: BTreeMap<String, Recipe>,
    presets: BTreeMap<String, Definition>,
    bytes: usize,
}

struct Source<'a> {
    pack: &'a str,
    depends: &'a BTreeSet<String>,
}

impl Source<'_> {
    fn get<'a, T>(
        &self,
        table: &'a BTreeMap<String, T>,
        field: &str,
        id: &str,
    ) -> Result<&'a T, String> {
        if let Some((ns, _)) = id.split_once(':') {
            if ns != self.pack && !self.depends.contains(ns) {
                return Err(format!(
                    "{field} 引用了 {id}，请在 pack.txt 的 depends 声明 {ns}"
                ));
            }
        }
        table.get(id).ok_or_else(|| format!("{field} 找不到 {id}"))
    }
}

const CLASSES: [&str; 4] = ["palettes", "biomes", "continents", "presets"];

fn parse<'a, T: Deserialize<'a>>(text: &'a str) -> Result<T, String> {
    serde_json::from_str(text).map_err(|err| err.to_string())
}

impl Catalog {
    /// 传入一份包及其直接依赖。每项为分类相对路径（不含后缀）和原文。
    pub fn load<'a>(
        &mut self,
        pack: &str,
        depends: &BTreeSet<String>,
        entries: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<(), String> {
        let source = Source { pack, depends };
        let mut files = BTreeMap::new();
        for (path, text) in entries {
            let id = format!("{pack}:{path}");
            let Some(class) = CLASSES
                .iter()
                .position(|category| validate::resource(&id, category))
            else {
                return Err(format!(
                    "{pack}/worldgen_overrides/{path}.json 的 id 无效或分类未知"
                ));
            };
            self.bytes = self.bytes.saturating_add(text.len());
            if text.len() > MAX_FILE_BYTES || self.bytes > 8 * 1024 * 1024 {
                return Err(format!(
                    "{pack}/worldgen_overrides/{path}.json 超过文件或目录内存上限"
                ));
            }
            if files.insert((class, path), text).is_some() {
                return Err(format!("{pack}/worldgen_overrides/{path}.json 重复 id"));
            }
        }
        for ((class, path), text) in files {
            self.add(&source, CLASSES[class], format!("{pack}:{path}"), text)
                .map_err(|e| format!("{pack}/worldgen_overrides/{path}.json: {e}"))?;
        }
        Ok(())
    }

    fn add(
        &mut self,
        source: &Source<'_>,
        class: &str,
        id: String,
        text: &str,
    ) -> Result<(), String> {
        match class {
            "palettes" => {
                let p: Blocks = parse(text)?;
                validate::version(p.version)?;
                validate::palette(&p.surface, &p.rock)?;
                self.palettes.insert(id, p);
            }
            "biomes" => {
                let b: Biome = parse(text)?;
                validate::version(b.version)?;
                validate::biome(b.rain, b.snow_line, b.vegetation)?;
                source.get(&self.palettes, "palette", &b.palette)?;
                self.biomes.insert(id, b);
            }
            "continents" => {
                let c: Continent = parse(text)?;
                validate::version(c.version)?;
                validate::continent(c.size, c.relief, c.erosion, c.spacing)?;
                let b = source.get(&self.biomes, "biome", &c.biome)?;
                let p = &self.palettes[&b.palette];
                self.continents.insert(
                    id.clone(),
                    Recipe {
                        id,
                        weight: 1,
                        shape: c.shape,
                        size: c.size,
                        relief: c.relief,
                        erosion: c.erosion,
                        spacing: c.spacing,
                        biome: c.biome,
                        rain: b.rain,
                        snow_line: b.snow_line,
                        vegetation: b.vegetation,
                        palette: b.palette.clone(),
                        surface: p.surface.clone(),
                        rock: p.rock.clone(),
                    },
                );
            }
            "presets" => {
                let p: Preset = parse(text)?;
                validate::version(p.version)?;
                validate::preset(&p.name, &p.description, p.sea, p.continents.len())?;
                let mut recipes = Vec::new();
                for choice in p.continents {
                    let mut recipe = source
                        .get(&self.continents, "continents.id", &choice.id)?
                        .clone();
                    recipe.weight = choice.weight;
                    recipes.push(recipe);
                }
                let definition = Definition {
                    version: p.version,
                    id: id.clone(),
                    name: p.name,
                    description: p.description,
                    surface_mode: p.surface_mode,
                    settlements: p.settlements,
                    sea: p.sea,
                    coast_warp: p.coast_warp,
                    hydrology_version: p.hydrology_version,
                    ecology_version: p.ecology_version,
                    recipes,
                };
                definition.validate()?;
                self.presets.insert(id, definition);
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    /// 以稳定标识排序后释放文件级临时索引。
    #[must_use]
    pub fn into_definitions(self) -> Vec<Definition> {
        self.presets.into_values().collect()
    }
}
