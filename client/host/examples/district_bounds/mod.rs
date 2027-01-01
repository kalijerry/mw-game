//! 可制作的矩形场地及其在存档中的坐标。
use super::district_columns::ColumnWidth;
use anyhow::{ensure, Context, Result};
use mw_save::WorldMeta;
use mw_world::{coord, Coord, CHUNK_SIZE, HORIZONTAL_LIMIT};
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
            -HORIZONTAL_LIMIT <= x_min
                && x_min < x_max
                && x_max <= HORIZONTAL_LIMIT
                && -HORIZONTAL_LIMIT <= z_min
                && z_min < z_max
                && z_max <= HORIZONTAL_LIMIT,
            "场地边界无效或超出世界坐标范围"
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

    pub(super) fn area(self) -> u128 {
        u128::from(self.x_max.abs_diff(self.x_min)) * u128::from(self.z_max.abs_diff(self.z_min))
    }

    pub(super) fn column_count(self) -> u128 {
        let width =
            |range: RangeInclusive<Coord>| u128::from(range.end().abs_diff(*range.start())) + 1;
        width(self.x_chunks()) * width(self.z_chunks())
    }

    pub(super) fn column_width(self) -> ColumnWidth {
        let x = self.x_chunks();
        let z = self.z_chunks();
        let lo = (*x.start()).min(*z.start());
        let hi = (*x.end()).max(*z.end());
        if lo >= Coord::from(i8::MIN) && hi <= Coord::from(i8::MAX) {
            ColumnWidth::Byte
        } else if lo >= Coord::from(i16::MIN) && hi <= Coord::from(i16::MAX) {
            ColumnWidth::Short
        } else {
            ColumnWidth::World
        }
    }
}
