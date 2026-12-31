//! `mw-genome` 遗传、突变、基因库、注入与编解码跨模块接线集成测试。

use mw_genome::*;

struct TestSite(u8, u8, u32);

impl SiteView for TestSite {
    fn climate(&self) -> Climate {
        Climate {
            temp: self.0,
            humid: self.1,
        }
    }
    fn block_within(&self, _block: &str, _radius: u8) -> bool {
        false
    }
    fn fluid_micro(&self, fluid: &str) -> u32 {
        if fluid == "water" {
            self.2
        } else {
            0
        }
    }
    fn region(&self) -> &str {
        "plain"
    }
}

fn bee_schema() -> Schema {
    Schema::from_json(include_str!("fixtures/bee_schema.json")).unwrap()
}

fn bee_mutations(s: &Schema) -> MutationTable {
    MutationTable::from_json(s, include_str!("fixtures/bee_mutations.json")).unwrap()
}

fn crop_schema() -> Schema {
    Schema::from_json(r#"{"kind":"crop","loci":[{"id":"species","alleles":[{"id":"reed","dominant":true},{"id":"wheat","dominant":false}]},{"id":"yield","ordered":true,"alleles":[{"id":"y0","dominant":true},{"id":"y1","dominant":false}]}]}"#).unwrap()
}

fn g(first: u16, second: u16) -> Gene {
    Gene { first, second }
}

fn bee(s: Gene, w: Gene, t: Gene, identified: u32) -> Genome {
    Genome {
        genes: vec![s, w, t],
        identified,
    }
}

fn rk(seed: u64, subject: u64, event: u64) -> KeyedRoller {
    KeyedRoller {
        seed,
        subject,
        event,
    }
}

fn enc_genome(s: &Schema, genome: &Genome) -> Vec<u8> {
    let mut e = Enc::new();
    write_genome(&mut e, s, genome);
    e.finish()
}

fn dec_genome(
    bytes: &[u8],
    s: &Schema,
    fb: &Fallbacks,
    log: &mut RewriteLog,
) -> Result<Genome, String> {
    let mut d = Dec::new(bytes);
    let out = read_genome(&mut d, s, fb, log)?;
    d.finish()?;
    Ok(out)
}

#[test]
fn breeding_mutation_bank_template_and_codec_full_pipeline() {
    let s = bee_schema();
    let t = bee_mutations(&s);
    let m = bee(g(2, 0), Gene::pure(1), Gene::pure(0), 0b111);
    let f = bee(g(2, 1), Gene::pure(2), Gene::pure(1), 0b111);
    assert_eq!((sample_allele(&s, &m, 0), sample_allele(&s, &f, 0)), (0, 1));

    let site = TestSite(2, 1, 0);
    let mut r = SeqRoller::new(&[0, 0, 5000, 0, 0, 5000, 100]);
    let mut child = inherit(&s, &m, &f, &mut r);
    assert_eq!((child.identified, child.validate(&s)), (0, Ok(())));

    let rep = mutate_child(&s, &t, &m, &f, &site, &mut r, &mut child);
    assert_eq!((rep.hit, r.left(), child.genes[0].first), (Some(0), 0, 2));
    assert_eq!(child.identified, 0);

    // 注入仅将目标位点设为纯合且已鉴定；有序升档不改动已鉴定掩码。
    inject(&s, &mut child, 0, 2).unwrap();
    assert_eq!(child.identified, 0b001);
    assert_eq!(child.expressed(&s, 2), 0); // t0(显性) 压过 t1(隐性)
    assert_eq!(raise_ordered(&s, &mut child, 2), Ok(1));
    assert_eq!((child.identified, child.genes[2]), (0b001, Gene::pure(1)));

    let mut bank = GeneBank::new();
    for locus in 0..s.loci.len() {
        bank.register(&s, locus, sample_allele(&s, &child, locus));
    }
    let tmpl = build_template(&s, &bank, &[Some(2), Some(1), Some(1)]).unwrap();
    let pure_g = template_genome(&s, &tmpl);
    assert_eq!(pure_g.identified, 0b111);
    assert!(pure_g.genes.iter().all(Gene::is_pure));

    let mut e = Enc::new();
    e.bytes(&bank.encode());
    write_genome(&mut e, &s, &child);
    write_genome(&mut e, &s, &pure_g);
    let wire = e.finish();

    let mut d = Dec::new(&wire);
    let back_bank = GeneBank::decode(d.bytes().unwrap()).unwrap();
    let mut log = RewriteLog::default();
    let back_child = read_genome(&mut d, &s, &Fallbacks::default(), &mut log).unwrap();
    let back_pure = read_genome(&mut d, &s, &Fallbacks::default(), &mut log).unwrap();
    d.finish().unwrap();
    assert_eq!((back_bank, back_child, back_pure), (bank, child, pure_g));
    assert!(log.rows.is_empty());
}

#[test]
fn mutation_parent_order_independence_and_high_key_determinism() {
    let s = bee_schema();
    let mut t = bee_mutations(&s);
    let water = Cond::Fluid {
        name: "water".into(),
        micro: 500,
    };
    t.rules[0].conds.push(water);
    let m = bee(g(2, 0), Gene::pure(0), Gene::pure(0), 0b111);
    let f = bee(g(2, 1), Gene::pure(2), Gene::pure(1), 0b111);
    let site = TestSite(2, 1, 600);

    for (seed, subj) in [
        (u64::MAX, 1u64 << 48),
        (0x1234_5678_9abc_def0, u64::MAX - 7),
    ] {
        let pair = (m.expressed(&s, 0), f.expressed(&s, 0));
        let r1 = mutate_rows(&t, pair, &site, &mut rk(seed, subj, 9));
        let r2 = mutate_rows(&t, (pair.1, pair.0), &site, &mut rk(seed, subj, 9));
        assert_eq!(r1, r2);

        let mut c1 = inherit(&s, &m, &f, &mut rk(seed, subj, 9));
        let mut c2 = inherit(&s, &f, &m, &mut rk(seed, subj, 9));
        let m1 = mutate_child(&s, &t, &m, &f, &site, &mut rk(seed, subj, 9), &mut c1);
        let m2 = mutate_child(&s, &t, &f, &m, &site, &mut rk(seed, subj, 9), &mut c2);
        assert_eq!(m1, m2);
        if m1.hit.is_some() {
            assert_eq!(c1.genes[0].first, c2.genes[0].first);
        }

        let mut rep = inherit(&s, &m, &f, &mut rk(seed, subj, 9));
        let mr = mutate_child(&s, &t, &m, &f, &site, &mut rk(seed, subj, 9), &mut rep);
        assert_eq!((mr, enc_genome(&s, &rep)), (m1, enc_genome(&s, &c1)));
    }

    let dry = TestSite(2, 1, 100);
    let mut target = m.clone();
    target.identified = 0b010;
    let miss = Missing::Fluid {
        name: "water".into(),
        need: 500,
        have: 100,
    };
    assert_eq!(
        force_mutate(&s, &t, &m, &f, &dry, &mut target),
        Err(vec![(0, vec![miss])])
    );
    assert_eq!(target.genes, m.genes);
    assert_eq!(force_mutate(&s, &t, &m, &f, &site, &mut target), Ok(0));
    assert_eq!(
        (
            target.genes[0],
            target.identified,
            sample_allele(&s, &target, 0)
        ),
        (Gene::pure(2), 0b010, 2)
    );
}

#[test]
fn bank_order_independence_schema_isolation_and_template_gaps() {
    let bee_s = bee_schema();
    let crop_s = crop_schema();
    let items = [
        (&bee_s, 0, 0),
        (&bee_s, 0, 2),
        (&bee_s, 1, 1),
        (&crop_s, 0, 0),
        (&crop_s, 1, 1),
    ];

    let (mut fwd, mut rev) = (GeneBank::new(), GeneBank::new());
    for &(s, locus, allele) in &items {
        assert!(fwd.register(s, locus, allele));
    }
    for &(s, locus, allele) in items.iter().rev() {
        assert!(rev.register(s, locus, allele));
    }
    assert_eq!((fwd.clone(), fwd.encode()), (rev.clone(), rev.encode()));
    assert_eq!(
        (fwd.progress(&bee_s), fwd.progress(&crop_s)),
        ((3, 9), (2, 4))
    );

    let gaps = build_template(&bee_s, &fwd, &[Some(1), None, Some(0)]).unwrap_err();
    let want = vec![
        Gap::NotRegistered("species".into()),
        Gap::NotPicked("work".into()),
        Gap::NotRegistered("temp_tol".into()),
    ];
    assert_eq!(gaps, want);

    let (only_bee, dropped) =
        GeneBank::decode_for(&fwd.encode(), std::slice::from_ref(&bee_s)).unwrap();
    assert_eq!(
        (
            dropped,
            only_bee.progress(&bee_s),
            only_bee.progress(&crop_s)
        ),
        (2, (3, 9), (0, 4))
    );
}

#[test]
fn codec_rejects_corrupt_inputs_atomically_without_polluting_rewrite_log() {
    let s = bee_schema();
    let mut expanded = s.clone();
    expanded.loci[0].alleles.push(AlleleDef {
        id: "old_dew".into(),
        dominant: false,
    });
    let g0 = bee(g(3, 1), Gene::pure(2), Gene::pure(0), 0b011);
    let mut bytes = enc_genome(&expanded, &g0);
    let fb = Fallbacks([("old_dew".into(), "shade".into())].into());
    let mut log = RewriteLog::default();

    let last = bytes.len() - 1;
    bytes[last] = 2;
    assert!(dec_genome(&bytes, &s, &fb, &mut log).is_err() && log.rows.is_empty());

    bytes[last] = 0;
    let decoded = dec_genome(&bytes, &s, &fb, &mut log).unwrap();
    assert_eq!(decoded.genes[0], Gene::pure(1));
    assert_eq!(log.rows, [(("old_dew".into(), "shade".into()), 1)].into());
    let mut trailing = bytes.clone();
    trailing.push(0xaa);
    assert!(dec_genome(&trailing, &s, &fb, &mut RewriteLog::default()).is_err());
    let bad_fb = Fallbacks([("old_dew".into(), "nonexistent".into())].into());
    assert!(dec_genome(&bytes, &s, &bad_fb, &mut log).is_err() && log.rows.len() == 1);

    let empty_key = Enc::new()
        .u8(1)
        .u32(1)
        .str("")
        .str("species")
        .str("wild")
        .finish();
    let dup_key = Enc::new()
        .u8(1)
        .u32(2)
        .str("bee")
        .str("species")
        .str("wild")
        .str("bee")
        .str("species")
        .str("wild")
        .finish();
    let mut bank_trail = GeneBank::new().encode();
    bank_trail.push(0);
    assert!(GeneBank::decode(&empty_key).is_err());
    assert!(GeneBank::decode(&dup_key).is_err());
    assert!(GeneBank::decode(&bank_trail).is_err());

    let mut g2 = decoded;
    g2.identify(32);
    g2.identify(99);
    assert!(!g2.is_identified(32) && !g2.is_identified(99) && g2.identified == 0b011);
    let snap = g2.clone();
    assert_eq!(
        inject(&s, &mut g2, 99, 0),
        Err(GenomeError::Allele { locus: 99, ix: 0 })
    );
    assert_eq!(g2, snap);
    assert_eq!(offspring_dist(Gene::pure(0), Gene::pure(0)).len(), 4);
}
