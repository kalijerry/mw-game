//! 从实际维度矿床生成源取样，复用二级勘测规则。

use super::Loader;
use mw_coord::Coord;
use mw_items::ItemRegistry;
use mw_packs::survey::{
    deposit_view, DepositInfo, DepositSurveyWorld, FieldInfo, Layer, SiteKey, SiteKind,
    DETECTOR_RANGE,
};
use mw_sandbox::mapping::drop_for_block;
use mw_world::BlockRegistry;
use std::collections::BTreeMap;

pub(in crate::authority) type SurveyedDeposits = Vec<(String, Vec<(String, u32)>)>;

struct Sample(BTreeMap<[Coord; 3], (usize, DepositInfo)>);

impl DepositSurveyWorld for Sample {
    fn deposits_in(&self, x0: Coord, z0: Coord, x1: Coord, z1: Coord) -> Vec<DepositInfo> {
        self.0
            .values()
            .filter(|(_, info)| {
                let [x, _, z] = info.key.pos;
                (x0..=x1).contains(&x) && (z0..=z1).contains(&z)
            })
            .map(|(_, info)| info.clone())
            .collect()
    }

    fn fields_in(&self, _: Coord, _: Coord, _: Coord, _: Coord) -> Vec<FieldInfo> {
        Vec::new()
    }
}

impl Loader {
    pub(in crate::authority) fn survey_deposit_extractor(
        &self,
        at: [Coord; 3],
        now_ms: u64,
        items: &ItemRegistry,
    ) -> Option<SurveyedDeposits> {
        let gen = self.generator.as_ref()?;
        if !gen.stage_names().contains(&"ores") {
            return None;
        }
        let [x, _, z] = at;
        let radius = DETECTOR_RANGE[1];
        let anchors = gen.deposits.anchors_in(
            gen.seed,
            gen.height.as_ref(),
            x.saturating_sub(radius),
            z.saturating_sub(radius),
            x.saturating_add(radius),
            z.saturating_add(radius),
        );
        let item_key = |id: mw_world::BlockId| {
            let mapped = self.remap.get(id.0 as usize)?;
            drop_for_block(items, &self.registry.def(*mapped)?.name)
        };
        let kinds = gen.deposits.kinds();
        let deposits = anchors
            .into_iter()
            .filter_map(|d| {
                let k = kinds.get(d.kind)?;
                let center = [d.x, d.y, d.z];
                let components = std::iter::once(k.main)
                    .chain(k.companions.iter().copied())
                    .chain(k.trace)
                    .map(|(id, weight)| item_key(id).map(|key| (key, weight)))
                    .collect::<Option<Vec<_>>>()?;
                let info = DepositInfo {
                    key: SiteKey {
                        kind: SiteKind::Deposit,
                        pos: center,
                    },
                    main: item_key(k.main.0)?,
                    comps: components,
                    band: 0,
                    remaining: 0,
                    root: center,
                };
                Some((center, (d.kind, info)))
            })
            .collect();
        let sample = Sample(deposits);
        let mut survey = Layer::default();
        survey.scan_into(&sample, 2, at, now_ms);
        let mut known = BTreeMap::new();
        for key in survey.eligible_for_extractor() {
            let Some((kind, info)) = sample.0.get(&key.pos) else {
                continue;
            };
            let Some(entry) = survey.get(&key) else {
                continue;
            };
            if let Some(parts) = deposit_view(info, entry).and_then(|view| view.comps) {
                known.entry(*kind).or_insert(parts);
            }
        }
        Some(
            known
                .into_iter()
                .map(|(kind, parts)| (kind.to_string(), parts))
                .collect(),
        )
    }
}
