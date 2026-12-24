//! 从 `manifest` 拆出：`valid_id`、`valid_dom`、`resolve_packs`。

use super::*;

pub(in super::super) fn valid_id(s: &str, dash: bool) -> bool {
    let b = s.as_bytes();
    b.first().is_some_and(u8::is_ascii_lowercase)
        && b[1..].iter().all(|&c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || (dash && c == b'-')
        })
}

pub(super) fn valid_dom(s: &str) -> bool {
    s.split_once(':').map_or_else(
        || valid_id(s, true),
        |(a, b)| valid_id(a, true) && valid_id(b, true),
    )
}

/// 校验全部玩法包清单并生成确定性拓扑加载顺序（与输入顺序无关）。
pub fn resolve_packs(eng: SemVer, manifests: &[PackManifest]) -> Result<PackPlan, PackError> {
    use PackError as E;
    let mut by_id = BTreeMap::new();
    for m in manifests {
        if !valid_id(m.id, false) {
            return Err(E::InvalidId(m.id.into(), m.id.into()));
        }
        if by_id.insert(m.id, m).is_some() {
            return Err(E::DuplicatePack(m.id.into()));
        }
    }
    let (mut ns, mut dom) = (BTreeMap::new(), BTreeMap::new());
    for &m in by_id.values() {
        let id = m.id;
        if !eng.satisfies(m.engine_min) {
            return Err(E::IncompatibleEngine(id.into(), m.engine_min, eng));
        }
        for &k in m.namespaces {
            if !valid_id(k, false) {
                return Err(E::InvalidId(id.into(), k.into()));
            }
            if let Some(p) = ns.insert(k, id).filter(|&x| x != id) {
                return Err(E::NamespaceConflict(k.into(), p.into(), id.into()));
            }
        }
        for &k in m.domains {
            if !valid_dom(k) {
                return Err(E::InvalidId(id.into(), k.into()));
            }
            if let Some(p) = dom.insert(k, id).filter(|&x| x != id) {
                return Err(E::DomainConflict(k.into(), p.into(), id.into()));
            }
        }
        for &o in m.conflicts {
            if !valid_id(o, false) {
                return Err(E::InvalidId(id.into(), o.into()));
            }
            if by_id.contains_key(o) {
                let (a, b) = if id <= o { (id, o) } else { (o, id) };
                return Err(E::MutuallyExclusive(a.into(), b.into()));
            }
        }
        for d in m.deps {
            if !valid_id(d.id, false) {
                return Err(E::InvalidId(id.into(), d.id.into()));
            }
            let Some(&t) = by_id.get(d.id) else {
                return Err(E::MissingDependency(id.into(), d.id.into()));
            };
            if !t.version.satisfies(d.min_version) {
                return Err(E::IncompatibleDependency(
                    id.into(),
                    d.id.into(),
                    d.min_version,
                    t.version,
                ));
            }
        }
    }
    let (mut ordered, mut done) = (Vec::with_capacity(by_id.len()), BTreeSet::new());
    while ordered.len() < by_id.len() {
        let Some(&m) = by_id
            .values()
            .find(|m| !done.contains(m.id) && m.deps.iter().all(|d| done.contains(d.id)))
        else {
            let stuck = by_id.keys().filter(|&&k| !done.contains(k));
            return Err(E::Cycle(stuck.map(|&k| k.into()).collect()));
        };
        done.insert(m.id);
        ordered.push(*m);
    }
    Ok(PackPlan { ordered })
}
