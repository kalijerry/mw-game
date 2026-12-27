"""The table behind `pack_item_looks`: item key pattern | form color [sign].

Read top down, the first full match wins, so names that a wide pattern would take stand first. Keys are matched without their tier. A color with `~`
gives way to a material named in the key (`gear_tin` is tin), a sign with `~` to a word such as
`speed`. Signs come from `pack_glyphs`."""

from pack_item_rules_wide import WIDE_RULES

RULES = """
shock_powder | sack ~leaf
lithium_salt | dust water
separator_film | plaque glass
electrode_slurry | dust violet
wet_coil | coil water
electrode_coil | coil violet
pressed_coil | coil slate
electrode_strip | plate violet
cell_core | coil amber
green_cell | cell slate
body_panel | plate slate
pcb_laminate | plate amber
pcb_drilled | plate copper
pcb_etched | plate teal
pcb_masked | plate wood
pcb_mounted | plate violet
pcb_soldered | plate steel
pcb_chipped | plate glow
furnace_burden | dust amber
hot_slab | plaque amber ~heat
body_frame | plaque slate
body_wet | plaque water
body_painted | plaque amber
lye | dust snow
alum_liquor | dust bronze
alum_hydroxide | dust pearl
alumina | dust glass
foil_aluminum | plaque ~steel
profile_aluminum | rod ~steel
cement_feed | dust bronze
raw_meal | dust pearl
hot_meal|calcined_meal | dust bronze
clinker_hot | dust bronze
clinker | dust glass
cement | dust pearl
copper_charge | sack bronze
copper_matte | lump slate
blister_copper | lump copper
copper_anode | plate copper
copper_cathode | plate amber
copper_foil | plaque copper
water_sludge | dust bronze
sludge_cake | plaque bronze
silicon_brick | ingot slate
titanium_sand | dust slate
titanium_sponge | lump steel
magnesium | ingot pearl
magnesium_chloride | dust pearl
raw_silicon | lump slate
polysilicon | lump glass
aero_skin | plaque steel
fuselage_section | plaque steel grid
fuselage_painted | plaque slate grid
airframe_joined | plaque slate
plane_untested | plaque bronze grid
carbon_tow | plaque violet
servo_motor | coil copper
joint_reducer | coil steel
flat_coil | plate copper grid
joint_module | cell glass
sensor_head | cell teal
carrier_untested | crate slate
builder_untested | crate bronze
robot_carrier | crate glass
robot_builder | crate amber
composite_green | plaque teal
pv_junction | plaque slate
pv_cell | plaque violet grid
pv_junction_coated | plaque violet
pv_cell_fine | plaque teal grid
panel_filmed | plate violet
panel_exposed | plaque violet
panel_array | plaque teal grid
panel_cell | plaque glass
panel_module | plaque slate
panel_lit | plate copper
panel_thin | plaque copper grid
display_panel | plaque water
display_panel_fine | plaque teal
rocket_tank | ingot pearl
rocket_tank_printed | ingot slate
rocket_engine_raw | lump bronze
rocket_engine|nickel_matte|red_mud | lump copper
rocket_stage | ingot glass
rocket_booster | ingot snow
rocket_booster_used|drill_bit_heavy | ingot bronze
collector_satellite | plaque violet grid
propellant_can | sack water
rocket_(sounding|survey) | plaque amber
(clump_chart|rocket_miner)_a(_heavy)? | plaque bronze grid
(clump_chart|rocket_miner)_b(_heavy)? | plaque pearl grid
(clump_chart|rocket_miner)_c(_heavy)? | plaque slate grid
(clump_chart|rocket_miner)_d(_heavy)? | plaque water grid
survey_probe | plaque teal
vehicle_drone_used | emblem slate fan
rocket_carrier | plaque pearl
rocket_reusable | plaque slate
server_node | plaque slate grid
copper_busbar | plaque copper grid
soda_ash | dust slate
glass_batch|flotation_reagent | sack slate
glass_gob | lump amber
glass_ribbon | plaque water
glass_sheet | plate water
glass_blank | plate glass
substrate_glass | plate teal
hull_plate | plate steel
hull_block | plaque steel
hull_painted | plaque copper
hull_joined | cart copper
strain_template | card violet ~tag
tool_probe_rod | spear ~steel
capsule_homing | device teal
death_compass | emblem violet ~heart
overflow_void_kit | plaque violet target
endgame_trophy_.* | trophy gold
medal_warp_gate | emblem gold target
warp_seg_structure | plaque slate grid
warp_seg_power | coil amber
warp_seg_control | card teal chip
warp_seg_assembly | plaque violet gear
tungsten_platinum_green | lump slate
tungsten_platinum_billet | lump amber
tungsten_platinum_shell | plaque steel
ceramic_green | plate pearl
ceramic_substrate | plate glass grid
rotor_blank | rod slate
rotor_ground | gear slate
warp_truss | plaque steel gear
warp_footing | lump slate
warp_ring_rail | gear ~steel
warp_window | plate water
warp_bus | plaque copper
warp_reserve | device leaf
warp_trickle | plate violet
warp_fuel_gland | device amber
warp_logic | card slate chip
warp_field_board | card leaf chip
warp_console | device teal
warp_solver | device water
warp_aligner | emblem teal target
warp_rigger | emblem amber gear
warp_hauler | cart amber
warp_pusher | emblem copper fan
.*_tiny_dust|(powder|dust|fines|mix)_.*|.*_(dust|powder)|slag|tailings|ash|ash_plant|soot|sawdust|bran|peat|tungsten_concentrate|tungsten_oxide|nitro_compound|concentrate_.*|heavy_sand | dust ~slate
(ingot|boule)_.*|.*_ingot | ingot ~steel
slice_.*|plate_.*|.*_plate|label_plate|part_blast_plate | plate ~steel
(rod|source_rod|fission_rod)_.*|.*_rod | rod ~tubegreen
wire_.*|.*_wire|superconductor_.*|filament | coil ~copper
tube_.*|.*_tube|pack_hose|pipe_sight|pipe_plug | tube ~steel
gear_.*|.*_gear | gear ~copper
ruin_scrap_motor | rotor iron
ruin_scrap_board|(item_)?control_board|etched_board|substrate | card tubegreen chip
ruin_scrap_coil|part_spring | coil iron
ruin_scrap_valve|part_valve | plaque iron valve
ruin_scrap_casing|casing|machine_hull | crate ~steel
drive|drive_unit | plaque amber gear
actuator | plaque teal press
ore_chunk_.*|ore_cluster_.*|backfill|mat_clump_.*|mat_reef_slag|washed_.* | lump ~slate
mat_backfill_binder|decay_pellet_spent | dust slate
decay_pellet|grinding_ball|stellar_particle|catalyst|catalyst_precursor|mat_insulating_foam | pellets ~teal
red_crystal|mat_red_crystal|star_mark_crystal|resonance_crystal|warp_shard|gate_.*crystal|mat_reef_crystal|harvest_reef_crystal|part_freq_crystal | crystal ~violet
seed_resin_vine|seed_frost_moss|seed_crystal_cluster|seed_bag_wild | bag ~leaf seed
crop_seed_.*|seed_.*|harvest_near_spore | seeds ~wood
crop_ore_.* | grain ~wood
crop_(coffee|cocoa|hops|grape|berry|sunseed|peanut) | berry ~wood
crop_(carrot|beet|garlic|chili|leek) | root ~wood
crop_(potato|cucumber) | tuber ~wood
crop_(cabbage|shroom|glowcap|cotton) | cabbage ~wood
crop_(pumpkin|tomato|melon|cactus)|citrus|nut | round ~wood
crop_.*|straw|fodder|herb_bundle | grain ~wood
bread | loaf wood
raw_meat | meat crystal
cooked_egg | egg amber
fish_raw | fish tin
lunch_box | crate crystal
butter|cheese|cream|beeswax|propolis|fat | block ~amber
sapling.*|.*_sapling | sapling ~leaf
comb_.* | comb ~amber
hive_frame_.* | frame ~amber
bee_queen | emblem gold bee
bee_princess | emblem violet bee
bee_drone | emblem wood bee
honey|royal_jelly|syrup_maple|fruit_puree|glue|resin|vine_sap|mat_resin|essence_.*label|vinegar|clay_jar | jar ~amber
cookware_(clay_pot|ferment_jar) | pot copper
cookware_board | plate wood
cookware_pan | dial iron flame
cookware_.*|mortar_pestle | pot slate
potion_bottle | flask glass
(potion|brew_base|brew)_heat | flask crystal
(potion|brew_base)_(breath|swift) | flask water
(potion|brew_base)_(carry|hardy) | flask copper
(potion|brew_base)_(light|keen) | flask amber
(potion|brew_base)_(deft|forage) | flask vine
brew_mod_extend | flask teal
brew_mod_amplify | flask gold
brew_mod_.* | flask violet
paint_.*|spray_can | capsule ~crystal
strain_.*|culture_.*|catalyst_hand_flask|catalyst_regen_agent|medium_focus_.*|mutagen|acclimation_.*|herb_extract|sample_supplement|.*_vial|drill_fluid | flask ~tubegreen
fertilizer.*|harmony_fertilizer|feed_mix|bone_meal|chalk | sack ~leaf
organic_waste|biomass|wood_pulp|leach_residue|tar_residue|frost_moss|pollen_cluster | cabbage ~vine
bone|bone_shard|antler | bone snow
feather | feather snow
wool|fleece | cabbage snow
hide|chitin|membrane|lining_leather | cloth ~copper
cloth.*|.*cloth|lining_.*|mantle|work_jacket_cloth|insulation_layer|adapter_insulation|field_bedroll | cloth ~snow
rope|yarn|silk_thread|thread_.* | coil ~snow
paper|letter|survey_scroll|label_paper | paper copper lines
firewood|part_barrel_stave|handle_.*|wand_shaft_.* | rod ~wood
coke|plastic_scrap|stable_core|tool_shard | lump ~coal
.*brick|liner|stabilizer_brick | bricks ~copper
blueprint_book|blueprint_scanner | book water crane
blueprint.* | sheet water ~home
pattern_.* | sheet wood ~cross_tools
mold_.* | plaque copper ~cross_tools
.*(guide|manual|guide_book) | book leaf star
.*(atlas|archive|address_book)|quest_book | book water eye
research_log|route_ledger|.*_log | book violet lines
.*(compass)|pedometer | dial gold needle
.*(map|map_item|map_chart) | paper water target
.*trophy.* | trophy gold
.*medal.* | medal gold
dense_atlas_stamp_.* | medal copper
dense_frame | plaque ~steel bars
star_forge_ash | dust violet
compressed_ash | block ~coal
confinement_ring | ring water
confinement_ring_t2 | ring violet
confinement_ring_t3 | ring gold
degenerate_matter | orb ~violet
degenerate_matter_t2 | orb ~water
degenerate_matter_t3 | orb ~gold
dense_block | block ~violet
dense_matrix | orb ~teal
dense_core_.*|primal_.*core|mat_frost_core|star_core_fuel|star_fuel_feedstock|life_orb | orb ~violet
region_sample | capsule copper
bulk_capsule|capsule.* | capsule teal
cargo_pod|.*(crate|case)|parcel | crate ~wood
reward_bag_boost | bag gold star
reward_bag.* | bag crystal
bag_.*|pack_.*|freq_pouch | bag ~wood
fuel_cell|cell|cell_disposable|(suit_)?battery.*|capacitor.*|essence_cell|station_fuel | cell ~amber
cell_empty | cell slate
floodlight_fuel|lamp_bulb | bulb gold
canister_.*|.*_canister|oxidizer|regulator | capsule ~water
lens|beam_lens_long|holo_glasses_lens | lens water
.*(goggles|glasses|visor) | glasses water
chip | card gold chip
wafer | dial violet wafer
wafer_blank | dial slate wafer
wafer_clean | dial water wafer
wafer_doped | dial crystal wafer
wafer_filmed | dial teal wafer
lead_frame | plaque copper grid
ic | card gold chip
ic_mounted | card copper chip
ic_wired | card amber link
ic_molded | card slate chip
smd_part|discrete_part|.*chip|compute_unit|resolver_parallel_unit|dispatch_disk|part_disk_blank | card teal chip
.*_card|filter_card.*|replicate_template|infusion_pattern|essence_extract_pattern | card violet ~tag
filter|scrubber|essence_filter|feed_grate_filter|part_mesh | plaque glass filter
accelerator|source_.* | plaque violet orbit
blade_(wood|metal|composite)|turbine_rotor_.*|part_vacuum_fan | rotor ~wood
(tool_)?(axe)|.*_axe | axe ~steel
.*_(shovel)|tool_transplant_spade | shovel ~steel
.*_hoe|.*_mattock_.* | hoe ~wood
blade_axe_.* | axe ~steel
blade_shovel_.* | shovel ~steel
blade_cleaver_.*|tool_cleaver|machete|(blade|tool)_knife.*|tool_grafter|chisel|scraper|tool_scraper|file | knife ~steel
blade_pickaxe_.*|.*pickaxe|tool_pick_survey|tool_mattock | pick ~steel
blade_hammer_.*|(tool_)?hammer|frame_tool | hammer ~steel
blade_sword_.*|.*sword | sword ~steel
blade_spear_.*|tool_spear|tool_sampling_needle | spear ~steel
binding_.* | ring ~wood
.*sickle | sickle steel
.*wrench|cable_cutter|rotor_puller|multi_tool | wrench steel
.*brush.* | brush ~amber
.*(rock_saw|cut_tool|core_drill|drill_bit|suit_drill) | drill amber
wand_cap|wand_focus_.* | orb violet
wand.*|ritual_planner | wand ~wood
blowtorch|handheld_tap | device amber flame
.*(scanner|prospector|detector|detector_handheld|probe|soil_probe|locator|accessor|orderer|info_screen|readout|terminal_portable|sensor|surveyor|config_copy)|plot_door_relink | device teal
tool_watering_can | pot water
research_sample | flask violet
tool_carry_hook | sickle steel
tool_.*(basket|scoop) | bag wood
tool_label_key|key | emblem gold key
container_lock|part_lock_cylinder | emblem steel lock
measure_tape | dial amber lines
.*(helmet|hood|armor_head) | helmet ~teal
(armor_chest|.*_chest|suit_core|work_jacket|suit_shield_chest|suit_thruster) | chest ~teal
(armor_legs|.*_legs) | legs ~teal
(armor_feet|.*_boots) | boots ~teal
work_gloves|machine_mover | gloves copper
shield_.* | emblem ~steel shield
(.*_)?ring|part_seal_ring|pipe_color_band|mat_seal_gasket|barrel_expander|suit_seal|adapter_sealed | ring ~gold
trinket_.*belt.*|fastener_.*|clasp_.* | ring ~copper
charm_.*|trinket_.* | emblem violet ~heart
sigil_haste|sigil_swim | plaque violet rune_a
sigil_compress | plaque violet rune_b
sigil_light | plaque violet rune_c
sigil_grow | plaque violet rune_d
sigil_water|rune_blank | plaque violet rune_e
omni_instrument | plaque violet ~star
omni_core_factory | crystal bronze gear
omni_core_magic | crystal violet star
omni_core_kitchen | crystal coral pot
omni_core_apiary | crystal amber bee
omni_core_expedition | crystal teal eye
omni_core_voyage | crystal water orbit
omni_core_village | crystal leaf home
""" + WIDE_RULES
