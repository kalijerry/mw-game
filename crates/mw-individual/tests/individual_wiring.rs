//! 跨模块接线测试：`mw-individual` 与 `mw-genome`、`mw-items`（背包、附加数据、存档）的协同不变量。
use mw_genome::{Enc, Gene, Genome, Schema};
use mw_individual::{attach, decode, encode, is_individual, kind, read, strip, INDIVIDUAL_KEY};
use mw_items::save::{from_json, to_json};
use mw_items::{Inventory, ItemRegistry, ItemStack};

const NOTE_KEY: &str = "sample.note";

fn bee_schema() -> Schema {
    Schema::from_json(
        r#"{"kind":"bee","loci":[
        {"id":"species","alleles":[{"id":"wild","dominant":true},{"id":"shade","dominant":false}]},
        {"id":"work","alleles":[{"id":"slow","dominant":false},{"id":"steady","dominant":true}]},
        {"id":"temper","alleles":[{"id":"calm","dominant":true},{"id":"brisk","dominant":false}]}]}"#,
    )
    .unwrap()
}

fn bee_schema_reordered() -> Schema {
    Schema::from_json(
        r#"{"kind":"bee","loci":[
        {"id":"temper","alleles":[{"id":"brisk","dominant":false},{"id":"calm","dominant":true}]},
        {"id":"species","alleles":[{"id":"shade","dominant":false},{"id":"wild","dominant":true}]},
        {"id":"work","alleles":[{"id":"steady","dominant":true},{"id":"slow","dominant":false}]}]}"#,
    )
    .unwrap()
}

fn crop_schema() -> Schema {
    Schema::from_json(
        r#"{"kind":"crop","loci":[
        {"id":"variety","alleles":[{"id":"grain","dominant":true},{"id":"frost","dominant":false}]}]}"#,
    )
    .unwrap()
}

fn registry() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[
        {"key":"drone_carrier","name":"drone","category":"material","max_stack":16},
        {"key":"seed_packet","name":"seed","category":"material","max_stack":16}]}"#,
    )
    .unwrap()
}

fn gene(first: u16, second: u16) -> Gene {
    Gene { first, second }
}

fn bee_genome(pairs: [(u16, u16); 3], identified: u32) -> Genome {
    Genome {
        genes: pairs.iter().map(|&(a, b)| gene(a, b)).collect(),
        identified,
    }
}

fn expressed_id<'a>(s: &'a Schema, g: &Genome, locus: usize) -> &'a str {
    &s.loci[locus].alleles[g.expressed(s, locus) as usize].id
}

#[test]
fn encode_decode_matches_attach_bytes_and_is_deterministic() {
    let reg = registry();
    let schema = bee_schema();
    let base = ItemStack::new(reg.id("drone_carrier").unwrap(), 1);
    let genome = bee_genome([(1, 0), (0, 1), (1, 1)], 0b101);

    let raw_first = encode(&schema, &genome);
    assert_eq!(raw_first, encode(&schema, &genome));

    let attached = attach(&reg, base, &schema, &genome).unwrap();
    assert_eq!(attached, attach(&reg, base, &schema, &genome).unwrap());
    assert_eq!(reg.entry(attached, INDIVIDUAL_KEY), Some(raw_first.clone()));
    assert_eq!(decode(&raw_first, &schema).unwrap(), genome);
}

#[test]
fn decode_rejects_malformed_version_kind_count_and_trailing_bytes() {
    let schema = bee_schema();
    let valid = encode(&schema, &bee_genome([(0, 1), (1, 0), (0, 0)], 0b010));

    assert!(decode(&[], &schema).is_err());
    assert!(decode(&valid[..valid.len() - 1], &schema).is_err());

    let mut trailing = valid.clone();
    trailing.push(0xAA);
    assert!(decode(&trailing, &schema).is_err());

    for bad_ver in [0u8, 2u8] {
        let mut buf = valid.clone();
        buf[0] = bad_ver;
        assert!(decode(&buf, &schema).is_err());
    }
    assert!(decode(&valid, &crop_schema()).is_err());

    let mut two_loci = Enc::new();
    two_loci.u8(1).str("bee").u8(2);
    assert!(decode(&two_loci.finish(), &schema).is_err());
}

#[test]
fn attach_rejects_invalid_genome_and_preserves_original_stack() {
    let reg = registry();
    let schema = bee_schema();
    let base = reg.with_entry(
        ItemStack::new(reg.id("drone_carrier").unwrap(), 3),
        NOTE_KEY,
        Some(b"field-a".to_vec()),
    );

    let bad_len = Genome {
        genes: vec![gene(0, 0)],
        identified: 0,
    };
    let bad_first = bee_genome([(2, 0), (0, 0), (0, 0)], 0);
    let bad_second = bee_genome([(0, 0), (0, 9), (0, 0)], 0);
    for invalid in [&bad_len, &bad_first, &bad_second] {
        assert!(attach(&reg, base, &schema, invalid).is_err());
    }

    assert!(!is_individual(&reg, base));
    assert_eq!(base.count, 3);
    assert_eq!(reg.entry(base, NOTE_KEY), Some(b"field-a".to_vec()));
}

#[test]
fn reordered_schema_preserves_alleles_identification_and_expression() {
    let reg = registry();
    let (src, dst) = (bee_schema(), bee_schema_reordered());
    let base = ItemStack::new(reg.id("drone_carrier").unwrap(), 1);
    let genome = bee_genome([(1, 0), (0, 1), (1, 1)], 0b101);

    let decoded = decode(&encode(&src, &genome), &dst).unwrap();
    let stack = attach(&reg, base, &src, &genome).unwrap();
    let read_back = read(&reg, stack, &dst).unwrap().unwrap();
    assert_eq!(decoded, read_back);

    // 原始：species=(shade,wild) 显 wild；work=(slow,steady) 显 steady；temper=(brisk,brisk) 显 brisk。
    // 重排：[temper, species, work]，且各基因位等位顺序翻转。
    assert_eq!(read_back.genes, [Gene::pure(0), gene(0, 1), gene(1, 0)]);
    // 0b101 => 原 locus 0 (species) 与 locus 2 (temper) 已鉴定，locus 1 (work) 未鉴定。
    assert!(decoded.is_identified(0)); // temper (原 2)
    assert!(decoded.is_identified(1)); // species (原 0)
    assert!(!decoded.is_identified(2)); // work (原 1)
    assert_eq!(expressed_id(&dst, &decoded, 0), "brisk");
    assert_eq!(expressed_id(&dst, &decoded, 1), "wild");
    assert_eq!(expressed_id(&dst, &decoded, 2), "steady");
}

#[test]
fn kind_peeks_header_only_and_rejects_invalid_prefixes() {
    let reg = registry();
    let base = ItemStack::new(reg.id("drone_carrier").unwrap(), 1);
    assert_eq!(kind(&reg, base), None);

    let empty = reg.with_entry(base, INDIVIDUAL_KEY, Some(Vec::new()));
    assert_eq!(kind(&reg, empty), None);

    let mut header_only = Enc::new();
    header_only.u8(1).str("bee");
    let partial = reg.with_entry(base, INDIVIDUAL_KEY, Some(header_only.finish()));
    assert_eq!(kind(&reg, partial).as_deref(), Some("bee"));
    assert!(read(&reg, partial, &bee_schema()).is_err());

    let mut bad_utf8 = Enc::new();
    bad_utf8.u8(1).bytes(&[0xFF, 0xFE]);
    let corrupt_kind = reg.with_entry(base, INDIVIDUAL_KEY, Some(bad_utf8.finish()));
    assert_eq!(kind(&reg, corrupt_kind), None);

    let short_len = reg.with_entry(base, INDIVIDUAL_KEY, Some(vec![1, 5, 0, 0]));
    assert_eq!(kind(&reg, short_len), None);
}

#[test]
fn strip_and_attach_preserve_count_and_unrelated_entries() {
    let reg = registry();
    let schema = bee_schema();
    let base = reg.with_entry(
        ItemStack::new(reg.id("drone_carrier").unwrap(), 4),
        NOTE_KEY,
        Some(b"hive-02".to_vec()),
    );
    let g1 = bee_genome([(0, 0), (1, 1), (0, 0)], 0b001);
    let g2 = bee_genome([(1, 1), (0, 0), (1, 1)], 0b110);

    let s1 = attach(&reg, base, &schema, &g1).unwrap();
    assert_eq!(s1.count, 4);
    assert_eq!(reg.entry(s1, NOTE_KEY), Some(b"hive-02".to_vec()));
    assert_eq!(read(&reg, s1, &schema).unwrap(), Some(g1));

    let s2 = attach(&reg, s1, &schema, &g2).unwrap();
    assert_eq!(s2.count, 4);
    assert_eq!(reg.entry(s2, NOTE_KEY), Some(b"hive-02".to_vec()));
    assert_eq!(read(&reg, s2, &schema).unwrap(), Some(g2));

    let stripped = strip(&reg, s2);
    assert_eq!(stripped, base);
    assert!(!is_individual(&reg, stripped));
    assert_eq!(stripped.count, 4);
    assert_eq!(reg.entry(stripped, NOTE_KEY), Some(b"hive-02".to_vec()));
}

#[test]
fn inventory_conservation_and_save_json_round_trip() {
    let reg = registry();
    let bee = bee_schema();
    let drone_id = reg.id("drone_carrier").unwrap();
    let plain = ItemStack::new(drone_id, 2);
    let g_unid = bee_genome([(0, 1), (1, 1), (0, 0)], 0);
    let g_id = bee_genome([(0, 1), (1, 1), (0, 0)], 0b001);
    let a = attach(&reg, ItemStack::new(drone_id, 2), &bee, &g_unid).unwrap();
    let b = attach(&reg, ItemStack::new(drone_id, 3), &bee, &g_unid).unwrap();
    let c = attach(&reg, ItemStack::new(drone_id, 1), &bee, &g_id).unwrap();

    let mut inv = Inventory::new(6);
    assert!(inv.insert(&reg, plain).is_none());
    assert!(inv.insert(&reg, a).is_none());
    assert!(inv.insert(&reg, b).is_none());
    assert!(inv.insert(&reg, c).is_none());

    assert_eq!(inv.count(drone_id), 8);
    assert_eq!(inv.get(0).unwrap().count, 2);
    assert_eq!(inv.get(1).unwrap().count, 5);
    assert_eq!(inv.get(2).unwrap().count, 1);
    assert!(inv.get(3).is_none());

    let json = to_json(&reg, &inv);
    let loaded = from_json(&reg, &json).unwrap();
    assert_eq!(loaded.count(drone_id), 8);
    assert_eq!(read(&reg, loaded.get(0).unwrap(), &bee).unwrap(), None);
    assert_eq!(
        read(&reg, loaded.get(1).unwrap(), &bee).unwrap(),
        Some(g_unid.clone())
    );
    assert_eq!(
        read(&reg, loaded.get(2).unwrap(), &bee).unwrap(),
        Some(g_id)
    );

    let mut merged = Inventory::new(2);
    assert!(merged.insert(&reg, plain).is_none());
    assert!(merged.insert(&reg, strip(&reg, a)).is_none());
    assert_eq!(merged.get(0).unwrap().count, 4);
    assert!(merged.get(1).is_none());
}

#[test]
fn species_isolation_across_shared_inventory() {
    let reg = registry();
    let bee = bee_schema();
    let crop = crop_schema();
    let drone_base = ItemStack::new(reg.id("drone_carrier").unwrap(), 1);
    let seed_base = ItemStack::new(reg.id("seed_packet").unwrap(), 1);

    let drone = attach(
        &reg,
        drone_base,
        &bee,
        &bee_genome([(0, 0), (1, 1), (0, 1)], 0b111),
    )
    .unwrap();
    let seed_genome = Genome {
        genes: vec![Gene {
            first: 1,
            second: 0,
        }],
        identified: 0b1,
    };
    let seed = attach(&reg, seed_base, &crop, &seed_genome).unwrap();

    assert_eq!(kind(&reg, drone).as_deref(), Some("bee"));
    assert_eq!(kind(&reg, seed).as_deref(), Some("crop"));
    assert!(read(&reg, drone, &crop).is_err());
    assert!(read(&reg, seed, &bee).is_err());
    assert_eq!(read(&reg, seed, &crop).unwrap(), Some(seed_genome));
    assert!(read(&reg, drone, &bee).unwrap().unwrap().is_identified(0));
    assert!(read(&reg, drone, &bee).unwrap().unwrap().is_identified(1));
    assert!(read(&reg, drone, &bee).unwrap().unwrap().is_identified(2));
}
