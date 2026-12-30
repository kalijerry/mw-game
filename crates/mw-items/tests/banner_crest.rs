//! 旗帜与盾牌多层纹章确定性二进制编解码与校验回归测试。

use std::collections::BTreeSet;

use mw_items::armor_dye::StandardDye;
use mw_items::banner_crest::{
    BannerCrest, CrestError, CrestLayer, CrestPattern, CrestPatternTier, ShieldCrestPayload,
    BANNER_CREST_DOMAIN, BANNER_CREST_VERSION, MAX_CREST_LABEL_BYTES, MAX_CREST_LAYERS,
    SHIELD_CREST_DOMAIN,
};
use mw_payload::Payload;

#[test]
fn crest_pattern_catalog_roundtrips_and_tiers() {
    let mut ids = BTreeSet::new();
    let mut slugs = BTreeSet::new();
    let mut basic = 0usize;
    let mut collectible = 0usize;
    for pat in CrestPattern::ALL {
        assert_ne!(pat.id(), 0);
        assert!(ids.insert(pat.id()));
        assert!(slugs.insert(pat.slug()));
        assert_eq!(CrestPattern::from_id(pat.id()), Some(pat));
        assert_eq!(CrestPattern::from_slug(pat.slug()), Some(pat));
        match pat.tier() {
            CrestPatternTier::Basic => {
                assert!(!pat.requires_template());
                basic += 1;
            }
            CrestPatternTier::Collectible => {
                assert!(pat.requires_template());
                collectible += 1;
            }
        }
    }
    assert_eq!(basic, 20);
    assert_eq!(collectible, 8);
    assert_eq!(CrestPattern::from_id(0), None);
    assert_eq!(CrestPattern::from_id(255), None);
    assert_eq!(CrestPattern::from_slug("unknown"), None);
}

#[test]
fn banner_crest_layer_limit_and_pop() {
    let mut crest = BannerCrest::new(StandardDye::White);
    let layers = [
        (CrestPattern::Border, StandardDye::Blue),
        (CrestPattern::StripeTop, StandardDye::Red),
        (CrestPattern::DiagonalCross, StandardDye::Yellow),
        (CrestPattern::Circle, StandardDye::Black),
        (CrestPattern::Star, StandardDye::Cyan),
        (CrestPattern::Crown, StandardDye::Orange),
    ];
    for (pat, color) in layers {
        crest.add_layer(pat, color).unwrap();
    }
    assert_eq!(crest.layers().len(), MAX_CREST_LAYERS);
    assert_eq!(
        crest.add_layer(CrestPattern::Flame, StandardDye::Green),
        Err(CrestError::LayerLimitExceeded(MAX_CREST_LAYERS + 1))
    );
    let top = crest.pop_layer().unwrap();
    assert_eq!(top.pattern, CrestPattern::Crown);
    assert_eq!(top.color, StandardDye::Orange);
    assert_eq!(crest.layers().len(), MAX_CREST_LAYERS - 1);
}

#[test]
fn banner_crest_roundtrips_all_colors_and_labels() {
    for base in StandardDye::ALL {
        let mut crest = BannerCrest::new(base);
        crest.add_layer(CrestPattern::SunCrest, base).unwrap();
        let bytes = crest.encode();
        assert_eq!(BannerCrest::decode(&bytes).unwrap(), crest);
        assert_eq!(bytes, crest.encode());
    }
}

#[test]
fn banner_crest_label_validation_and_codec() {
    let crest = BannerCrest::from_parts(
        StandardDye::Blue,
        vec![
            CrestLayer {
                pattern: CrestPattern::Border,
                color: StandardDye::White,
            },
            CrestLayer {
                pattern: CrestPattern::Compass,
                color: StandardDye::Yellow,
            },
        ],
        Some("  北港灯塔  "),
    )
    .unwrap();
    assert_eq!(crest.label(), Some("北港灯塔"));

    let encoded = crest.encode();
    let decoded = BannerCrest::decode(&encoded).unwrap();
    assert_eq!(decoded, crest);

    assert_eq!(
        BannerCrest::from_parts(StandardDye::Red, vec![], Some("   ")),
        Err(CrestError::InvalidLabel)
    );
    let too_long = "a".repeat(MAX_CREST_LABEL_BYTES + 1);
    assert_eq!(
        BannerCrest::from_parts(StandardDye::Red, vec![], Some(&too_long)),
        Err(CrestError::InvalidLabel)
    );
}

#[test]
fn shield_crest_apply_and_domain_isolation() {
    let banner = BannerCrest::from_parts(
        StandardDye::Red,
        vec![CrestLayer {
            pattern: CrestPattern::Diamond,
            color: StandardDye::Black,
        }],
        Some("守望"),
    )
    .unwrap();

    let shield = ShieldCrestPayload::apply(None, &banner).unwrap();
    assert_eq!(
        ShieldCrestPayload::apply(Some(&shield), &banner),
        Err(CrestError::AlreadyDecorated)
    );

    let s_bytes = shield.encode();
    assert_eq!(ShieldCrestPayload::decode(&s_bytes).unwrap(), shield);
    assert_eq!(
        BannerCrest::decode(&s_bytes),
        Err(CrestError::InvalidTag(b'S'))
    );
    assert_eq!(
        ShieldCrestPayload::decode(&banner.encode()),
        Err(CrestError::InvalidTag(b'B'))
    );

    let b_payload = banner.to_payload().unwrap();
    assert_eq!(b_payload.domain, BANNER_CREST_DOMAIN);
    assert_eq!(b_payload.version, BANNER_CREST_VERSION);
    assert_eq!(BannerCrest::from_payload(&b_payload).unwrap(), banner);
    assert_eq!(
        ShieldCrestPayload::from_payload(&b_payload),
        Err(CrestError::InvalidDomain)
    );

    let s_payload = shield.to_payload().unwrap();
    assert_eq!(s_payload.domain, SHIELD_CREST_DOMAIN);
    assert_eq!(
        ShieldCrestPayload::from_payload(&s_payload).unwrap(),
        shield
    );
    assert_eq!(
        BannerCrest::from_payload(&s_payload),
        Err(CrestError::InvalidDomain)
    );

    let wrong_ver = Payload {
        domain: BANNER_CREST_DOMAIN.to_owned(),
        version: BANNER_CREST_VERSION + 1,
        bytes: banner.encode(),
    };
    assert_eq!(
        BannerCrest::from_payload(&wrong_ver),
        Err(CrestError::InvalidVersion(BANNER_CREST_VERSION + 1))
    );
}

#[test]
fn banner_decoder_rejects_corrupt_streams() {
    assert_eq!(BannerCrest::decode(&[]), Err(CrestError::Truncated));
    assert_eq!(
        BannerCrest::decode(&[b'B', 1, 0]),
        Err(CrestError::Truncated)
    );
    assert_eq!(
        BannerCrest::decode(&[b'B', 9, 0, 0, 0]),
        Err(CrestError::InvalidVersion(9))
    );
    assert_eq!(
        BannerCrest::decode(&[b'B', 1, 16, 0, 0]),
        Err(CrestError::InvalidColor(16))
    );
    assert_eq!(
        BannerCrest::decode(&[b'B', 1, 0, 7, 0]),
        Err(CrestError::LayerLimitExceeded(7))
    );
    assert_eq!(
        BannerCrest::decode(&[b'B', 1, 0, 1, 0, 0, 0]),
        Err(CrestError::InvalidPattern(0))
    );
    assert_eq!(
        BannerCrest::decode(&[b'B', 1, 0, 0, 2]),
        Err(CrestError::InvalidFlag(2))
    );
    assert_eq!(
        BannerCrest::decode(&[b'B', 1, 0, 0, 0, 99]),
        Err(CrestError::TrailingBytes)
    );
    assert_eq!(
        BannerCrest::decode(&[b'B', 1, 0, 0, 1, 2, 0xFF, 0xFE]),
        Err(CrestError::CorruptUtf8)
    );
}
