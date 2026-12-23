use mw_mod_magic::{DyeView, EnrichView, SewingView};
use mw_runtime::sites::supply_link::Needs;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::Site;

#[test]
fn sewing_consumes_cloth_and_ships_the_garment() {
    let mut table = SewingView::place(&[]).unwrap();
    table.edit("store", &["cloth", "12"]).unwrap();
    table.edit("sew", &["jacket", "1"]).unwrap();
    table.edit("sew", &["hood", "1"]).unwrap();
    assert!(table.edit("sew", &["hood", "1"]).is_err());
    assert_eq!(
        table.stock(),
        [("work_hood_t1".into(), 1), ("work_jacket_t1".into(), 1)]
    );
    table.edit("unload", &["work_hood_t1", "1"]).unwrap();
    assert_eq!(SewingView::decode(&table.encode()).unwrap(), table);
}

#[test]
fn leftover_cloth_can_be_withdrawn() {
    let mut table = SewingView::place(&[]).unwrap();
    table.edit("store", &["cloth", "5"]).unwrap();
    assert_eq!(table.held(), [("cloth".into(), 5)]);
    table.edit("withdraw", &[]).unwrap();
    assert_eq!(table.stored, [0; 3]);
    assert_eq!(table.stock(), [("cloth".into(), 5)]);
}

#[test]
fn enrichment_takes_four_rigid_per_ore() {
    let mut table = EnrichView::place(&[]).unwrap();
    table.edit("store", &["iron_ore", "3"]).unwrap();
    assert_eq!(table.need(), Some(("rigid".into(), 12)));
    assert_eq!(table.accepts("copper_ore"), 0);
    assert!(table.edit("fill", &["flow", "4"]).is_err());
    let taken = table.edit("fill", &["rigid", "9"]).unwrap();
    assert_eq!(taken, 9u32.to_le_bytes());
    assert_eq!(table.stock(), [("ore_cluster_iron".into(), 2)]);
    assert_eq!(table.need(), Some(("rigid".into(), 3)));
    assert_eq!(EnrichView::decode(&table.encode()).unwrap(), table);
    table.edit("withdraw", &[]).unwrap();
    assert_eq!(table.queue, None);
    assert_eq!(
        table.stock(),
        [("iron_ore".into(), 1), ("ore_cluster_iron".into(), 2)]
    );
}

#[test]
fn reinforced_tiers_also_take_plates() {
    let mut table = SewingView::place(&[]).unwrap();
    table.edit("store", &["cloth", "8"]).unwrap();
    assert!(table.edit("sew", &["jacket", "2"]).is_err());
    assert_eq!(table.stored[0], 8, "料不够不扣");
    table.edit("store", &["plate_bronze", "4"]).unwrap();
    table.edit("sew", &["jacket", "2"]).unwrap();
    assert_eq!(table.stored, [0; 3]);
    assert_eq!(table.stock(), [("work_jacket_t2".into(), 1)]);
    assert_eq!(SewingView::decode(&table.encode()).unwrap(), table);
}

#[test]
fn the_vat_recolours_carpet_with_water_and_dye() {
    let mut vat = DyeView::place(&[]).unwrap();
    vat.edit("store", &["carpet_white", "3"]).unwrap();
    vat.edit("store", &["dye_red", "2"]).unwrap();
    assert_eq!(vat.accepts("dye_blue"), 0);
    assert!(vat.stock().is_empty(), "没有水不染");
    vat.edit("store", &["bucket_water", "1"]).unwrap();
    assert_eq!(
        vat.stock(),
        [("bucket".into(), 1), ("carpet_red".into(), 2)]
    );
    assert_eq!(vat.water, 6);
    assert_eq!(DyeView::decode(&vat.encode()).unwrap(), vat);
    assert!(vat.held().contains(&("carpet_white".into(), 1)));
}
