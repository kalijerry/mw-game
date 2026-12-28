//! 带朝向的方块放下时传的是朝向序号；不收参数的站点也要能建起来。

use mw_factory_host::{SiteBinding, SiteHost};
use mw_runtime::sites::{Site, SiteViews, Sites};
use mw_runtime::{BuildError, Builder, Module, ModuleSet};
use mw_world::{BlockDef, BlockPos, BlockRegistry, Registry, StateKind, World, WorldEvent, AIR};
use std::num::NonZeroU64;

/// 和多数不分朝向的站点一样：放置时多给一个参数就拒绝。
#[derive(Clone)]
struct Plain;

impl Site for Plain {
    const ID: &'static str = "base:test_plain";
    type View = ();
    fn place(args: &[&str]) -> Result<Self, String> {
        args.is_empty()
            .then_some(Self)
            .ok_or_else(|| "放置不带参数".into())
    }
    fn edit(&mut self, _: &str, _: &[&str]) -> Result<Vec<u8>, String> {
        Err("不认识的操作".into())
    }
    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        None
    }
    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        false
    }
    fn view(&self) {}
    fn encode(&self) -> Vec<u8> {
        Vec::new()
    }
    fn decode(_: &[u8]) -> Result<Self, String> {
        Ok(Self)
    }
}

struct PlainModule;
impl Module for PlainModule {
    fn id(&self) -> &'static str {
        Plain::ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Sites::<Plain>::new(b.seed()))
    }
}

#[test]
fn a_site_that_takes_no_arguments_is_built_for_every_facing() {
    let mut reg = Registry::new();
    let block = BlockDef::solid("test:plain_block", 0);
    let base = reg.register_stateful(block, StateKind::Facing4).unwrap();
    let mut modules = ModuleSet::new();
    modules.add(PlainModule);
    let binding = SiteBinding {
        block: "test:plain_block",
        target: Plain::ID,
        place_args: "",
    };
    let mut host = SiteHost::new(&modules, &[binding], &reg).unwrap();
    for turn in 0..4u8 {
        let pos = BlockPos::new(turn.into(), 0, 0);
        let new = reg.variant(base, turn).unwrap();
        host.apply(
            &World::new(),
            &[WorldEvent::BlockChanged { pos, old: AIR, new }],
        );
        let views = host.snapshot::<SiteViews<()>>().unwrap();
        let at = mw_runtime::BlockPos::new(pos.x, pos.y, pos.z);
        assert!(views.get(&at).is_some(), "朝向 {turn} 没建起站点");
    }
}
