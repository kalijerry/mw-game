//! 可制作的矩形场地及其在存档中的坐标。
use anyhow::{ensure, Context, Result};
use mw_save::WorldMeta;
use mw_world::{coord, Coord, CHUNK_SIZE};
use std::ops::RangeInclusive;

const KEY: &str = "world.bounds";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Bounds {
    pub(super) x_min: Coord,
    pub(super) z_min: Coord,
    pub(super) x_max: Coord,
    pub(super) z_max: Coord,
}

impl Bounds {
    pub(super) const LEGACY: Self = Self {
        x_min: -250,
        z_min: -250,
        x_max: 250,
        z_max: 250,
    };

    fn parse<'a>(values: impl IntoIterator<Item = &'a str>) -> Result<Self> {
        let coords: Vec<Coord> = values
            .into_iter()
            .map(str::parse)
            .collect::<Result<_, _>>()?;
        let [x_min, z_min, x_max, z_max]: [Coord; 4] =
            coords.try_into().ok().context("场地需要四个边界坐标")?;
        ensure!(
            (1..=8192).contains(&x_max)
                && (1..=8192).contains(&z_max)
                && x_min == -x_max
                && z_min == -z_max,
            "场地边界无效或边长超过 16384 米"
        );
        Ok(Self {
            x_min,
            z_min,
            x_max,
            z_max,
        })
    }

    pub(super) fn import_args(args: &[String]) -> Result<(&[String], Self)> {
        match args.len() {
            5 | 6 => Ok((args, Self::LEGACY)),
            10 | 11 if args[args.len() - 5] == "--bounds" => {
                let split = args.len() - 5;
                let bounds = Self::parse(args[split + 1..].iter().map(String::as_str))?;
                Ok((&args[..split], bounds))
            }
            _ => anyhow::bail!("建档需要来源、版本、出生点和可选名称、场地边界"),
        }
    }

    pub(super) fn from_meta(meta: &WorldMeta) -> Result<Self> {
        match meta.records.get(KEY) {
            Some(value) => Self::parse(value.split(',')),
            None => Ok(Self::LEGACY),
        }
    }

    pub(super) fn write(self, meta: &mut WorldMeta) {
        let Self {
            x_min,
            z_min,
            x_max,
            z_max,
        } = self;
        meta.records
            .insert(KEY.into(), format!("{x_min},{z_min},{x_max},{z_max}"));
    }

    pub(super) fn contains(self, x: Coord, z: Coord) -> bool {
        (self.x_min..self.x_max).contains(&x) && (self.z_min..self.z_max).contains(&z)
    }

    pub(super) fn x_chunks(self) -> RangeInclusive<Coord> {
        self.x_min.div_euclid(coord(CHUNK_SIZE))..=(self.x_max - 1).div_euclid(coord(CHUNK_SIZE))
    }

    pub(super) fn z_chunks(self) -> RangeInclusive<Coord> {
        self.z_min.div_euclid(coord(CHUNK_SIZE))..=(self.z_max - 1).div_euclid(coord(CHUNK_SIZE))
    }

    pub(super) fn area(self) -> usize {
        ((self.x_max - self.x_min) * (self.z_max - self.z_min)) as usize
    }

    pub(super) fn column_count(self) -> usize {
        self.x_chunks().count() * self.z_chunks().count()
    }

    pub(super) fn wide_columns(self) -> bool {
        self.x_max > 2048 || self.z_max > 2048
    }
}
