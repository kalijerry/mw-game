//! 外接部件：缺哪台用不了哪类命令；接上后能逐位刻录模板、按模板培育、诱变台上一对。
use mw_genome::{Gene, Genome};
use mw_husbandry::{bee_genome_bytes, bee_schema};
use mw_mod_culture::{CultureModule, CultureSnapshot, CultureView, Part, CULTURE_ID};
use mw_runtime::{ModuleSet, RawCmd, World, WorldConfig};

struct Lab {
    world: World,
    op: u64,
}

impl Lab {
    fn new() -> Self {
        let world = ModuleSet::new()
            .add(CultureModule)
            .build(WorldConfig::default())
            .unwrap();
        let mut lab = Self { world, op: 0 };
        assert!(lab.run("place 0 0 0"));
        lab
    }
    fn run(&mut self, cmd: &str) -> bool {
        self.op += 1;
        let cmd = RawCmd {
            target: CULTURE_ID.into(),
            player: 1,
            op: self.op,
            expected_revision: self.world.snapshot::<CultureSnapshot>().unwrap().0,
            payload: cmd.as_bytes().to_vec(),
        };
        self.world.submit(cmd).is_ok()
    }
    fn view(&self) -> &CultureView {
        &self.world.snapshot::<CultureSnapshot>().unwrap().1[&mw_runtime::BlockPos::new(0, 0, 0)]
    }
    /// 答复挂着的邻格读取，`blocks` 之外的格子是别的方块。
    fn attach(&mut self, blocks: &[&str]) {
        self.world.advance(5_000).unwrap();
        let requests = self.view().requests.clone();
        let [mw_runtime::sites::world_link::WorldRequest::Read { id, offsets }] = &requests[..]
        else {
            panic!("应有一条邻格读取：{requests:?}");
        };
        let mut names: Vec<&str> = blocks.to_vec();
        names.resize(offsets.len(), "other");
        assert!(self.run(&format!("world 0 0 0 {id} {}", names.join(" "))));
    }
}

fn bee(species: &str) -> String {
    let s = bee_schema();
    let mut genes = vec![Gene::pure(0); s.loci.len()];
    let i = s.locus("species").unwrap();
    genes[i] = Gene::pure(s.allele(i, species).unwrap());
    let g = Genome {
        genes,
        identified: (1 << s.loci.len()) - 1,
    };
    bee_genome_bytes(&g)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[test]
fn each_command_needs_its_part() {
    let mut lab = Lab::new();
    assert!(lab.run(&format!("load 0 0 0 queen {}", bee("field"))));
    assert!(lab.run(&format!("load 0 0 0 drone {}", bee("shade"))));
    assert!(lab.run("stock 0 0 0 mutagen 1"));
    assert!(!lab.run("mutate_first 0 0 0"), "没有诱变舱");
    assert_eq!(lab.view().genomes.len(), 2, "开不了工两只都留着");
    lab.attach(&["base:mutagen_chamber_t4"]);
    assert_eq!(lab.view().parts, [Part::Chamber]);
    assert!(!lab.run("template_pick 0 0 0"), "没有刻录台");
    assert!(lab.run("mutate_first 0 0 0"));
    assert!(lab.view().genomes.is_empty());
    lab.world.advance(120_000).unwrap();
    let out = &lab.view().genomes[0];
    let species = bee_schema().locus("species").unwrap();
    let nectar = bee_schema().allele(species, "nectar").unwrap();
    assert_eq!(out.genes[species].first, nectar);
}

#[test]
fn a_template_is_picked_locus_by_locus_then_grown() {
    let mut lab = Lab::new();
    lab.attach(&[
        "base:template_writer_t4",
        "base:growth_vat_t5",
        "base:sampler_t2",
    ]);
    // 取样六个位点，每个把同一只蜂的性状登记进基因库。
    let loci: Vec<String> = bee_schema().loci.iter().map(|l| l.id.clone()).collect();
    for locus in &loci {
        assert!(lab.run("stock 0 0 0 fluid_extract 4"));
        assert!(lab.run(&format!("sample 0 0 0 {} {locus}", bee("field"))));
        lab.world.advance(30_000).unwrap();
    }
    assert_eq!(lab.view().bank.0, 6);
    assert!(!lab.run("template_write 0 0 0"), "位点没选齐");
    for i in 0..loci.len() {
        assert!(lab.run("template_pick 0 0 0"));
        if i + 1 < loci.len() {
            assert!(lab.run("next_target 0 0 0"));
        }
    }
    assert!(!lab.run("template_write 0 0 0"), "没有数据卡");
    assert!(lab.run("stock 0 0 0 data_card 1"));
    assert!(lab.run("template_write 0 0 0"));
    assert!(lab.view().template);
    assert!(lab.run("stock 0 0 0 culture_medium 360"));
    assert!(lab.run("grow_template 0 0 0 false"));
    lab.world.advance(200_000).unwrap();
    assert_eq!(lab.view().female, [false]);
    assert!(lab.view().template, "模板不消耗");
}

/// 部件与命令一一对应；离得远的部件要靠着一台贴终端的部件才算数。
#[test]
fn every_step_has_its_own_part() {
    let mut lab = Lab::new();
    assert!(lab.run(&format!("load 0 0 0 queen {}", bee("field"))));
    for stock in ["fluid_extract 8", "fruit_puree 200", "honey 100"] {
        assert!(lab.run(&format!("stock 0 0 0 {stock}")));
    }
    let sample = format!("sample 0 0 0 {} species", bee("field"));
    for cmd in [
        sample.as_str(),
        "incubate 0 0 0 yeast",
        "inoculate 0 0 0 yeast",
    ] {
        assert!(!lab.run(cmd), "{cmd} 不该能做");
    }
    // 第 7 格起离终端两步：旁边第 1 格空着时不算。
    let mut far = vec!["other"; 6];
    far.push("base:sampler_t2");
    lab.attach(&far);
    assert!(lab.view().parts.is_empty());
    far[0] = "base:ferment_vat";
    lab.attach(&far);
    assert_eq!(lab.view().parts, [Part::Sampler, Part::Ferment]);
    assert!(lab.run(&sample));
    assert!(lab.run("inoculate 0 0 0 yeast"));
    lab.world.advance(30_000).unwrap();
    lab.attach(&["base:incubator_t2"]);
    assert!(lab.run("incubate 0 0 0 leach"));
    lab.world.advance(600_000).unwrap();
    assert_eq!(lab.view().stock.get("strain_leach"), Some(&1));
    // 发酵缸一批吃 4 果泥，培养箱一管只吃 1 果泥、1 蜂蜜（暂定）。
    assert_eq!(lab.view().stock.get("fruit_puree"), Some(&195));
    assert_eq!(lab.view().stock.get("honey"), Some(&99));
}
