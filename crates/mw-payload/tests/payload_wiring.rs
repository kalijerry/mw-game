use std::collections::BTreeMap;

use mw_payload::{
    export_payload, import_payload, BlockEntityPayload, ItemKeys, Payload, PayloadError, Reader,
    Writer, MAX_BYTES,
};

struct TableKeys {
    id_to_key: BTreeMap<u32, &'static str>,
    key_to_id: BTreeMap<&'static str, u32>,
}

impl TableKeys {
    fn from_pairs(pairs: &[(u32, &'static str)]) -> Self {
        let mut id_to_key = BTreeMap::new();
        let mut key_to_id = BTreeMap::new();
        for &(id, key) in pairs {
            id_to_key.insert(id, key);
            key_to_id.insert(key, id);
        }
        Self {
            id_to_key,
            key_to_id,
        }
    }
}

impl ItemKeys for TableKeys {
    fn key_of(&self, item: u32) -> Option<String> {
        self.id_to_key.get(&item).map(|s| (*s).to_string())
    }

    fn id_of(&self, key: &str) -> Option<u32> {
        self.key_to_id.get(key).copied()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct CrateEntity {
    slots: Vec<(u32, u64)>,
    seen_import_version: Option<u8>,
    import_called: bool,
}

impl BlockEntityPayload for CrateEntity {
    fn domain(&self) -> &'static str {
        "crate"
    }

    fn version(&self) -> u8 {
        2
    }

    fn export(&self, keys: &dyn ItemKeys) -> Option<Vec<u8>> {
        if self.slots.is_empty() {
            return None;
        }
        let mut w = Writer::new();
        w.u32(self.slots.len() as u32);
        for &(item_id, qty) in &self.slots {
            if let Some(key) = keys.key_of(item_id) {
                w.str(&key).u64(qty);
            }
        }
        Some(w.finish())
    }

    fn import(
        &mut self,
        version: u8,
        bytes: &[u8],
        keys: &dyn ItemKeys,
    ) -> Result<(), PayloadError> {
        self.import_called = true;
        self.seen_import_version = Some(version);
        let mut r = Reader::new(bytes);
        let count = r.u32()? as usize;
        let mut decoded = Vec::new();
        for _ in 0..count {
            let key = r.str()?;
            let qty = r.u64()?;
            if let Some(id) = keys.id_of(&key) {
                decoded.push((id, qty));
            }
        }
        self.slots = decoded;
        Ok(())
    }
}

struct FixedExportEntity {
    domain: &'static str,
    version: u8,
    bytes: Option<Vec<u8>>,
}

impl BlockEntityPayload for FixedExportEntity {
    fn domain(&self) -> &'static str {
        self.domain
    }

    fn version(&self) -> u8 {
        self.version
    }

    fn export(&self, _keys: &dyn ItemKeys) -> Option<Vec<u8>> {
        self.bytes.clone()
    }

    fn import(
        &mut self,
        _version: u8,
        _bytes: &[u8],
        _keys: &dyn ItemKeys,
    ) -> Result<(), PayloadError> {
        Ok(())
    }
}

#[test]
fn empty_export_returns_none_and_size_bounds_are_enforced() {
    let keys = TableKeys::from_pairs(&[]);
    let empty = CrateEntity::default();
    assert_eq!(export_payload(&empty, &keys), Ok(None));

    let at_limit = FixedExportEntity {
        domain: "crate",
        version: 1,
        bytes: Some(vec![0xAB; MAX_BYTES]),
    };
    let payload = export_payload(&at_limit, &keys)
        .expect("payload at MAX_BYTES must succeed")
        .expect("non-empty export must produce payload");
    assert_eq!(payload.domain, "crate");
    assert_eq!(payload.version, 1);
    assert_eq!(payload.bytes.len(), MAX_BYTES);

    let over_limit = FixedExportEntity {
        domain: "crate",
        version: 1,
        bytes: Some(vec![0xAB; MAX_BYTES + 1]),
    };
    assert_eq!(
        export_payload(&over_limit, &keys),
        Err(PayloadError::TooLarge(MAX_BYTES + 1))
    );
}

#[test]
fn export_import_remaps_item_ids_by_stable_key_and_skips_unknown() {
    let src_keys = TableKeys::from_pairs(&[(10, "iron_ingot"), (20, "copper_plate"), (30, "gear")]);
    let dst_keys = TableKeys::from_pairs(&[(500, "iron_ingot"), (700, "gear")]);

    let source = CrateEntity {
        slots: vec![(10, 42), (20, 7), (30, 1u64 << 40)],
        ..CrateEntity::default()
    };

    let p1 = export_payload(&source, &src_keys).unwrap().unwrap();
    let p2 = export_payload(&source, &src_keys).unwrap().unwrap();
    assert_eq!(p1, p2);

    let mut target = CrateEntity::default();
    import_payload(&mut target, &p1, &dst_keys).unwrap();
    assert!(target.import_called);
    assert_eq!(target.seen_import_version, Some(2));
    assert_eq!(target.slots, vec![(500, 42), (700, 1u64 << 40)]);
}

#[test]
fn import_rejects_domain_mismatch_and_newer_version_without_mutation() {
    let keys = TableKeys::from_pairs(&[(1, "iron_ingot")]);
    let mut target = CrateEntity {
        slots: vec![(1, 3)],
        ..CrateEntity::default()
    };

    let wrong_domain = Payload {
        domain: "tank".to_string(),
        version: 1,
        bytes: Vec::new(),
    };
    let err = import_payload(&mut target, &wrong_domain, &keys).unwrap_err();
    assert!(matches!(err, PayloadError::Invalid(_)));
    assert!(!target.import_called);
    assert_eq!(target.slots, vec![(1, 3)]);

    let too_new = Payload {
        domain: "crate".to_string(),
        version: 3,
        bytes: Vec::new(),
    };
    assert_eq!(
        import_payload(&mut target, &too_new, &keys),
        Err(PayloadError::UnknownVersion(3))
    );
    assert!(!target.import_called);
    assert_eq!(target.slots, vec![(1, 3)]);
}

#[test]
fn import_accepts_older_version_and_preserves_state_on_truncation() {
    let keys = TableKeys::from_pairs(&[(1, "iron_ingot")]);
    let mut w = Writer::new();
    w.u32(1).str("iron_ingot").u64(99);
    let older = Payload {
        domain: "crate".to_string(),
        version: 1,
        bytes: w.finish(),
    };

    let mut target = CrateEntity::default();
    import_payload(&mut target, &older, &keys).unwrap();
    assert_eq!(target.seen_import_version, Some(1));
    assert_eq!(target.slots, vec![(1, 99)]);

    let mut bad_w = Writer::new();
    bad_w.u32(2).str("iron_ingot").u64(5);
    let truncated = Payload {
        domain: "crate".to_string(),
        version: 2,
        bytes: bad_w.finish(),
    };
    let mut fresh = CrateEntity::default();
    assert_eq!(
        import_payload(&mut fresh, &truncated, &keys),
        Err(PayloadError::Truncated)
    );
    assert!(fresh.slots.is_empty());
}

#[test]
fn codec_little_endian_bounds_truncation_and_utf8_validation() {
    let mut w1 = Writer::new();
    w1.u8(u8::MAX)
        .u32(0x0102_0304)
        .u64(u64::MAX)
        .str("")
        .str("steel_beam");
    let mut w2 = Writer::new();
    w2.u8(u8::MAX)
        .u32(0x0102_0304)
        .u64(u64::MAX)
        .str("")
        .str("steel_beam");
    let b1 = w1.finish();
    let b2 = w2.finish();
    assert_eq!(b1, b2);
    assert_eq!(&b1[1..5], &[0x04, 0x03, 0x02, 0x01]);

    let mut r = Reader::new(&b1);
    assert_eq!(r.remaining(), b1.len());
    assert_eq!(r.u8(), Ok(u8::MAX));
    assert_eq!(r.u32(), Ok(0x0102_0304));
    assert_eq!(r.u64(), Ok(u64::MAX));
    assert_eq!(r.str().as_deref(), Ok(""));
    assert_eq!(r.str().as_deref(), Ok("steel_beam"));
    assert_eq!(r.remaining(), 0);

    let mut short_u32 = Reader::new(&[1, 2, 3]);
    assert_eq!(short_u32.u32(), Err(PayloadError::Truncated));
    assert_eq!(short_u32.remaining(), 3);

    let mut short_u64 = Reader::new(&[1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(short_u64.u64(), Err(PayloadError::Truncated));
    assert_eq!(short_u64.remaining(), 7);

    let mut short_str = Writer::new();
    short_str.u32(5).u8(b'a').u8(b'b');
    let short_str_bytes = short_str.finish();
    assert_eq!(
        Reader::new(&short_str_bytes).str(),
        Err(PayloadError::Truncated)
    );

    let mut invalid_utf8 = Writer::new();
    invalid_utf8.u32(2).u8(0xFF).u8(0xFE);
    let invalid_bytes = invalid_utf8.finish();
    assert!(matches!(
        Reader::new(&invalid_bytes).str(),
        Err(PayloadError::Invalid(_))
    ));
}

#[test]
fn payload_error_display_messages_are_non_empty() {
    let errors = [
        PayloadError::Truncated,
        PayloadError::UnknownVersion(9),
        PayloadError::Invalid("bad".to_string()),
        PayloadError::TooLarge(MAX_BYTES + 1),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
    }
}
