//! 有药效的药剂在物品表里是能喝的东西：不顶饱、饱着也能喝。

#[test]
fn potions_with_an_effect_are_drinkable_when_full() {
    let (items, _) = mw_content::default_items().unwrap();
    for (key, _) in mw_diet::POTIONS {
        let id = items.id(key.trim_start_matches("base:")).expect(key);
        let food = items.get(id).food.as_ref().expect(key);
        assert_eq!((food.satiety, food.always_edible), (0, true), "{key}");
    }
}
