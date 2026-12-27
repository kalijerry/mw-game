//! 配方表之外由世界、工厂和站点直接给的料。可达性测试和物品来源查询共用。

use mw_items::source::Way;

macro_rules! given {
    ($($item:literal $way:ident $note:literal;)*) => {
        /// `(物品, 大类, 说明的语言条目后缀)`。
        pub const GIVEN_SOURCES: &[(&str, Way, &str)] = &[$(($item, Way::$way, $note)),*];
    };
}

given! {
    "ice" World "world"; "pack_ice" World "world"; "blue_ice" World "world";
    "hide" Mob "mob";
    "wet_sponge" Interact "sponge";
    "ingot_steel" Plant "steelworks";
    "copper_busbar" Plant "copperworks"; "profile_aluminum" Plant "alumworks";
    "substrate_glass" Plant "glassworks"; "server_node" Plant "datacenter";
    "robot_builder" Plant "robot"; "robot_carrier" Plant "robot";
    "rocket_carrier" Plant "rocket";
    "bloom_pink" World "world"; "lavender" World "world"; "flower_violet" World "world";
    "log_birch" World "world"; "log_pine" World "world"; "log_redwood" World "world";
    "log_steam" World "world"; "limestone" World "world";
    "ore_chromium" World "world"; "ore_uranium" World "world";
    "ore_gold" World "world"; "ore_lead" World "world"; "ore_silver" World "world";
    "ore_chunk_iron" Plant "drill_rig"; "ore_chunk_copper" Plant "drill_rig";
    "ore_chunk_tin" Plant "drill_rig"; "ore_chunk_zinc" Plant "drill_rig";
    "cooled_basalt" World "world";
    "specialty_red_crystal" World "world"; "specialty_resin_vine" World "world";
    "ruin_brick" World "world"; "ruin_brick_cracked" World "world"; "ruin_floor" World "world";
    "ruin_pillar" World "world"; "ruin_stair" World "world";
    "clump_rock" World "world"; "clump_crust" World "world";
    "reef_crystal_rock" World "world"; "reef_slag_rock" World "world"; "reef_tundra_soil" World "world";
    "leaves_nut" World "world"; "leaves_citrus" World "world"; "leaves_maple" World "world";
    "leaves_giant" World "world"; "leaves_fruit" World "world"; "leaves_frost" World "world";
    "leaves_palm" World "world";
    "log_nut" World "world"; "log_citrus" World "world"; "log_maple" World "world";
    "log_giant" World "world"; "log_fruit" World "world"; "log_frost" World "world";
    "log_palm" World "world"; "log_resin" World "world";
    "syrup_maple" Farm "sap_tap";
    "vault_wall_cracked" World "world"; "vault_ceiling_cracked" World "world";
    "vault_floor_cracked" World "world"; "vault_lamp_broken" World "world";
    "comb_amber" Farm "apiary"; "comb_bone" Farm "apiary"; "comb_compost" Farm "apiary";
    "comb_deep" Farm "apiary"; "comb_dye_blue" Farm "apiary"; "comb_dye_red" Farm "apiary";
    "comb_dye_yellow" Farm "apiary"; "comb_ferment" Farm "apiary"; "comb_field" Farm "apiary";
    "comb_frost" Farm "apiary"; "comb_fruit" Farm "apiary"; "comb_marsh" Farm "apiary";
    "comb_milk" Farm "apiary"; "comb_oil" Farm "apiary"; "comb_seed" Farm "apiary";
    "comb_silk" Farm "apiary"; "comb_sugar" Farm "apiary"; "comb_wax" Farm "apiary";
    "pollen_cluster" Farm "apiary";
    "produce_chili" Farm "crop"; "produce_cotton" Farm "crop"; "produce_herb" Farm "crop";
    "produce_wheat" Farm "crop"; "produce_barley" Farm "crop"; "produce_rye" Farm "crop";
    "produce_rice" Farm "crop"; "produce_maize" Farm "crop"; "produce_coffee" Farm "crop";
    "produce_cocoa" Farm "crop";
    "egg" Farm "livestock"; "fleece" Farm "livestock"; "raw_meat" Farm "livestock";
    "milk" Farm "livestock"; "berry" Farm "crop"; "bone" Mob "mob";
    "cinder_shard" Mob "mob"; "rift_dust" Mob "mob"; "deep_crystal" World "world";
    "raw_fish" Interact "fishing";
    "herb_extract" Plant "still";
    "sulfur" Plant "copperworks";
    "plate_plastic" Plant "refinery";
    "cement" Plant "cement";
    "display_panel" Plant "display"; "display_panel_fine" Plant "display";
    "ic_g2" Plant "packaging"; "ic_g3" Plant "packaging"; "ic_g4" Plant "packaging";
    "battery_pack_t2" Plant "battery";
    "cell_t2_empty" Plant "discharge"; "cell_t3_empty" Plant "discharge";
    "fission_rod_aged" Plant "reactor";
    "fission_rod_cooled" Plant "cooling_pool";
    "stellar_particle" Plant "collector";
    "clump_chart_a" Plant "orbit"; "clump_chart_b" Plant "orbit";
    "clump_chart_c" Plant "orbit"; "clump_chart_d" Plant "orbit";
    "ore_chunk_clump_a" Plant "orbit"; "ore_chunk_clump_b" Plant "orbit";
    "ore_chunk_clump_c" Plant "orbit"; "ore_chunk_clump_d" Plant "orbit";
    "vehicle_drone_used" Plant "orbit";
    "propellant_can" Plant "rocket"; "rocket_sounding" Plant "rocket"; "rocket_carrier" Plant "rocket";
    "pv_cell_fine" Plant "solar";
    "catalyst_alloy_ingot" Plant "catalyst"; "primal_alloy_ingot" Plant "catalyst"; "stellar_alloy_ingot" Plant "catalyst";
}
