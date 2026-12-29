//! 配方表之外由世界、工厂和站点直接给的料。可达性测试和物品来源查询共用。
//!
//! 下面的旧表只减不增：新的来源写 `mw-content` 主题文件的 `given`。

use std::sync::OnceLock;

use mw_items::source::Way;

/// 汇总旧表、遗迹宝箱和主题文件的直接来源：`(物品, 大类, 说明的语言条目后缀)`。
pub fn given_sources() -> &'static [(&'static str, Way, &'static str)] {
    static ALL: OnceLock<Vec<(&str, Way, &str)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let old = LEGACY.iter().copied();
        // 只认底座声明且实际会装箱的材料。跨层重复只计一次，普通补给不跳过配方前置。
        let mut declared = mw_content::survival::theme_source_keys("ruins");
        let ruins = mw_ruins::home_loot_items()
            .filter(|&item| declared.remove(item))
            .map(|item| (item, Way::Structure, "ruin_chest"));
        old.chain(ruins).chain(mw_content::topic_given()).collect()
    })
}

macro_rules! given {
    ($($item:literal $way:ident $note:literal;)*) => {
        const LEGACY: &[(&str, Way, &str)] = &[$(($item, Way::$way, $note)),*];
    };
}

given! {
    "realm_ground_1" World "realm_halls"; "specialty_realm_1" World "realm_halls";
    "realm_ground_2" World "realm_halls"; "specialty_realm_2" World "realm_halls";
    "realm_ground_3" World "realm_halls"; "specialty_realm_3" World "realm_halls";
    "realm_ground_4" World "realm_halls"; "specialty_realm_4" World "realm_halls";
    "realm_ground_5" World "realm_halls"; "specialty_realm_5" World "realm_halls";
    "realm_ground_6" World "realm_halls"; "specialty_realm_6" World "realm_halls";
    "ice" World "world"; "pack_ice" World "world"; "blue_ice" World "world"; "dirt" World "world";
    "hide" Mob "mob"; "fat" Mob "mob"; "antler" Mob "mob"; "feather" Mob "mob";
    "chitin" Mob "mob"; "membrane" Mob "mob"; "shock_powder" Mob "mob";
    "wet_sponge" Interact "sponge";
    "vault_pedestal" Interact "vault_circuit";
    "ingot_steel" Plant "steelworks";
    "wafer_g2" Plant "wafer_stepper_t5"; "wafer_g3" Plant "wafer_stepper_t6"; "wafer_g4" Plant "wafer_stepper_t7";
    "medal_warp_gate" Interact "warp_gate";
    "mine_rail_crate" Plant "contract"; "harbor_crate" Plant "contract";
    "remote_station_crate" Plant "contract"; "sea_bridge_crate" Plant "contract";
    "offshore_platform_crate" Plant "contract"; "maglev_trunk_crate" Plant "contract";
    "sky_array_crate" Plant "contract";
    "hot_iron_ingot" Plant "smelter"; "hot_copper_ingot" Plant "smelter";
    "soot" Plant "smelter";
    "leach_residue" Plant "culture_vat";
    "copper_busbar" Plant "copperworks"; "profile_aluminum" Plant "alumworks";
    "substrate_glass" Plant "glassworks"; "server_node" Plant "datacenter"; "server_node_optical" Plant "datacenter";
    "industrial_strain" Plant "bio"; "crude_enzyme" Plant "bio"; "enzyme_prep" Plant "bio"; "dead_cells" Plant "bio";
    "seeded_scaffold" Plant "bio"; "raw_tissue" Plant "bio"; "mature_tissue" Plant "bio"; "neural_tissue" Plant "bio";
    "robot_builder" Plant "robot"; "robot_carrier" Plant "robot";
    "rocket_carrier" Plant "rocket";
    "conductive_filler" Plant "nano"; "graphene_sheet" Plant "nano"; "nanotube_filament" Plant "nano";
    "chopped_fiber" Plant "composite"; "flawed_laminate" Plant "composite";
    "wood_chip" Plant "paper"; "mech_pulp" Plant "paper"; "brown_stock" Plant "paper"; "kraft_pulp" Plant "paper";
    "bleached_pulp" Plant "paper"; "insulation_stock" Plant "paper"; "board_stock" Plant "paper"; "wet_web" Plant "paper";
    "pressed_web" Plant "paper"; "lime_mud" Plant "paper"; "green_smelt" Plant "paper"; "filter_paper" Plant "paper";
    "insulation_paper" Plant "paper"; "kraft_board" Plant "paper"; "drawing_paper" Plant "paper"; "printed_label" Plant "paper";
    "turbine_rotor_superalloy_worn" Plant "turbine"; "turbine_rotor_blisk_worn" Plant "turbine";
    "welded_member" Plant "welding"; "sound_plate" Plant "welding"; "pressure_weld" Plant "welding";
    "sound_pipe" Plant "welding";
    "cer_bearing" Plant "ceramic"; "cer_seal_ring" Plant "ceramic"; "cer_insert" Plant "ceramic";
    "cer_scrap" Plant "ceramic";
    "cer_ring_chip" Plant "ceramic"; "cer_sheet_offcut" Plant "ceramic"; "diamond_grit" Plant "ceramic";
    "am_injector" Plant "additive"; "am_exchanger" Plant "additive"; "am_joint_shell" Plant "additive";
    "ion_spent" Plant "plant";
    "fines_silicon" Plant "wafer_fab";
    "optical_scrap" Plant "optical_packaging";
    "power_scrap" Plant "power_burn_in";
    "lens_scrap" Plant "lens_inspection";
    "iso_heat_source" Plant "isotope"; "ndt_source" Plant "isotope"; "tracer_vial" Plant "isotope";
    "bloom_pink" World "world"; "lavender" World "world"; "flower_violet" World "world";
    "log_birch" World "world"; "log_pine" World "world"; "log_redwood" World "world";
    "log_steam" World "world"; "limestone" World "world";
    "ore_chromium" World "world"; "ore_uranium" World "world";
    "ore_gold" World "world"; "ore_lead" World "world"; "ore_silver" World "world";
    "ore_titanium" World "world"; "ore_iridium" World "world";
    "regolith_t1" World "world"; "regolith_t2" World "world"; "regolith_t3" World "world";
    "slag_rock" World "world"; "glassy_rock" World "world"; "vacuum_dust" World "world";
    "specialty_near_spore_bloom" World "world"; "specialty_near_rime_flower" World "world";
    "specialty_far_ash_cap" World "world"; "specialty_far_slag_bloom" World "world";
    "specialty_deep_glow_lichen" World "world";
    "ore_reef_crystal" World "world"; "ore_reef_slag" World "world";
    "specialty_reef_crystal" World "world"; "specialty_reef_slag" World "world";
    "specialty_reef_tundra" World "world";
    "ore_fluorite" World "world";
    "ore_apatite" World "world";
    "ore_chunk_iron" Plant "drill_rig"; "ore_chunk_copper" Plant "drill_rig";
    "ore_chunk_tin" Plant "drill_rig"; "ore_chunk_zinc" Plant "drill_rig";
    "cooled_basalt" World "world";
    "specialty_red_crystal" World "world"; "specialty_resin_vine" World "world";
    "specialty_frost_moss" World "world";
    "specialty_resin_knot" World "world";
    "specialty_saltbush" World "world";
    "specialty_blue_flax" World "world";
    "specialty_heather" World "world";
    "specialty_water_willow" World "world";
    "specialty_peat_clod" World "world";
    "specialty_snow_salt" World "world";
    "specialty_magnet_weed" World "world";
    "specialty_oil_spike" World "world";
    "specialty_nectar_cup" World "world";
    "specialty_tannin_bark" World "world";
    "specialty_latex_gourd" World "world";
    "specialty_wax_berry" World "world";
    "specialty_birch_curl" World "world";
    "specialty_gilt_fungus" World "world";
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
    "comb_arid" Farm "apiary"; "comb_berried" Farm "apiary"; "comb_boggy" Farm "apiary";
    "comb_bolls" Farm "apiary"; "comb_brimstone" Farm "apiary"; "comb_brine" Farm "apiary";
    "comb_briny" Farm "apiary"; "comb_caustic" Farm "apiary"; "comb_chalk" Farm "apiary";
    "comb_cinder" Farm "apiary"; "comb_coalseam" Farm "apiary"; "comb_crystal" Farm "apiary";
    "comb_cultured" Farm "apiary"; "comb_dew" Farm "apiary"; "comb_downy" Farm "apiary";
    "comb_dye_azure" Farm "apiary"; "comb_dye_black" Farm "apiary"; "comb_dye_cyan" Farm "apiary";
    "comb_dye_green" Farm "apiary"; "comb_dye_lime" Farm "apiary"; "comb_dye_magenta" Farm "apiary";
    "comb_dye_orange" Farm "apiary"; "comb_dye_rose" Farm "apiary"; "comb_dye_teal" Farm "apiary";
    "comb_dye_violet" Farm "apiary"; "comb_dye_white" Farm "apiary"; "comb_flax" Farm "apiary";
    "comb_fleecy" Farm "apiary"; "comb_glacier" Farm "apiary"; "comb_gluey" Farm "apiary";
    "comb_herbal" Farm "apiary"; "comb_humus" Farm "apiary"; "comb_kaolin" Farm "apiary";
    "comb_kiln" Farm "apiary"; "comb_mineral" Farm "apiary"; "comb_mutant" Farm "apiary";
    "comb_nectar" Farm "apiary"; "comb_nectarine" Farm "apiary"; "comb_nutrient" Farm "apiary";
    "comb_ore_bauxite" Farm "apiary"; "comb_ore_chromium" Farm "apiary"; "comb_ore_copper" Farm "apiary";
    "comb_ore_gold" Farm "apiary"; "comb_ore_iron" Farm "apiary"; "comb_ore_lead" Farm "apiary";
    "comb_ore_nickel" Farm "apiary"; "comb_ore_platinum" Farm "apiary"; "comb_ore_silver" Farm "apiary";
    "comb_ore_tin" Farm "apiary"; "comb_ore_titanium" Farm "apiary"; "comb_ore_tungsten" Farm "apiary";
    "comb_ore_uranium" Farm "apiary"; "comb_ore_zinc" Farm "apiary"; "comb_pollener" Farm "apiary";
    "comb_pulp" Farm "apiary"; "comb_resinous" Farm "apiary"; "comb_shade" Farm "apiary";
    "comb_snowy" Farm "apiary"; "comb_sovereign" Farm "apiary"; "comb_sporing" Farm "apiary";
    "comb_stone" Farm "apiary"; "comb_tinter" Farm "apiary";
    "pollen_cluster" Farm "apiary";
    "creature_archive" Mob "sampling"; "archive_bird" Mob "sampling"; "archive_hoofed" Mob "sampling";
    "archive_predator" Mob "sampling"; "archive_shore" Mob "sampling"; "archive_beast" Mob "sampling";
    "bee_queen" Farm "wild_hive"; "bee_drone" Farm "wild_hive";
    "produce_chili" Farm "crop"; "produce_cotton" Farm "crop"; "produce_herb" Farm "crop";
    "produce_wheat" Farm "crop"; "produce_barley" Farm "crop"; "produce_rye" Farm "crop";
    "produce_rice" Farm "crop"; "produce_maize" Farm "crop"; "produce_coffee" Farm "crop";
    "produce_cocoa" Farm "crop";
    "produce_peanut" Farm "crop"; "produce_sunseed" Farm "crop";
    "egg" Farm "livestock"; "fleece" Farm "livestock"; "raw_meat" Farm "livestock";
    "milk" Farm "livestock"; "berry" Farm "crop"; "bone" Mob "mob";
    "echo_shard" Mob "echo_shard";
    "cinder_shard" Mob "mob"; "rift_dust" Mob "mob"; "deep_crystal" World "world"; "ore_bauxite" World "world";
    "raw_fish" Interact "fishing"; "raw_salmon" Interact "fishing";
    "tropical_fish" Interact "fishing"; "pufferfish" Interact "fishing";
    "name_tag" Interact "fishing"; "nautilus_shell" Interact "fishing";
    "bowl" Interact "fishing"; "ink_sac" Interact "fishing";
    "tripwire_hook" Interact "fishing"; "water_bottle" Interact "fishing";
    "herb_extract" Plant "still";
    "resonance_crystal" Interact "infusion"; "harmony_alloy_ingot" Interact "infusion";
    "brew_dregs" Interact "cauldron";
    "infused_steel_ingot" Interact "infusion"; "decay_steel_ingot" Interact "infusion";
    "work_hood_t1" Interact "sewing";
    "sulfur" Plant "copperworks";
    "plate_plastic" Plant "refinery";
    "cement" Plant "cement";
    "red_mud" Plant "alum";
    "display_panel" Plant "display"; "display_panel_fine" Plant "display";
    "ic_g2" Plant "packaging"; "ic_g3" Plant "packaging"; "ic_g4" Plant "packaging";
    "bench_pass" Plant "plant";
    "battery_pack_t2" Plant "battery";
    "cell_t2_empty" Plant "discharge"; "cell_t3_empty" Plant "discharge";
    "fission_rod_aged" Plant "reactor";
    "fission_rod_spent" Plant "reactor"; "source_rod_depleted" Plant "reactor"; "decay_pellet_spent" Plant "reactor";
    "fission_rod_cooled" Plant "cooling_pool";
    "region_sample_t1" Interact "region_sample";
    "region_sample_t2" Interact "region_sample";
    "region_sample_t3" Interact "region_sample";
    "region_sample_t4" Interact "region_sample";
    "region_sample_t5" Interact "region_sample";
    "region_sample_t6" Interact "region_sample";
    "region_sample_t7" Interact "region_sample";
    "star_mark_crystal" Plant "star_mark";
    "stellar_particle" Plant "collector";
    "clump_chart_a" Plant "orbit"; "clump_chart_b" Plant "orbit";
    "clump_chart_c" Plant "orbit"; "clump_chart_d" Plant "orbit";
    "ore_chunk_clump_a" Plant "orbit"; "ore_chunk_clump_b" Plant "orbit";
    "ore_chunk_clump_c" Plant "orbit"; "ore_chunk_clump_d" Plant "orbit";
    "vehicle_drone_used" Plant "orbit";
    "orb_datum" Plant "orbital_station"; "orb_voltage" Plant "orbital_station";
    "orb_pressure" Plant "orbital_station"; "orb_blank" Plant "orbital_station";
    "orb_crystal" Plant "orbital_station"; "orb_fiber" Plant "orbital_station";
    "orb_alloy" Plant "orbital_station";
    "propellant_can" Plant "rocket"; "rocket_sounding" Plant "rocket";
    "servo_motor" Plant "robot"; "joint_module" Plant "robot"; "sensor_head" Plant "robot";
    "pv_cell_fine" Plant "solar";
    "catalyst_alloy_ingot" Plant "catalyst"; "primal_alloy_ingot" Plant "catalyst"; "stellar_alloy_ingot" Plant "catalyst"; "star_forge_ash" Plant "star_forge";
    "degenerate_matter" Plant "gravity_press"; "degenerate_matter_t2" Plant "gravity_press"; "degenerate_matter_t3" Plant "gravity_press";
    "heavy_target_spent" Plant "hot_line"; "island_nuclide" Plant "hot_line"; "long_heavy_nuclide" Plant "hot_line"; "nuclide_shards" Plant "hot_line";
    "ratio_card" Plant "quantum"; "foil_aluminum" Plant "alumworks"; "wafer_blank" Plant "plant";
}
