//! 菜单走查结果用游戏字库、绘制器和本机着色器离屏回放。
use super::*;
use raw::{Input,Patch};
use std::collections::HashMap;
use std::time::{Duration,Instant};

fn tessellate(list:&DrawList,size:egui::Vec2)->(Vec<u32>, Vec<u32>, u32){
    let ctx=egui::Context::default();
    let raw=egui::RawInput{
        screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,size)),
        ..Default::default()
    };
    let mut fonts=egui::FontDefinitions::default();
    let bytes=fs::read("../assets/fonts/cjk.ttf").unwrap();
    fonts.font_data.insert("cjk".into(),egui::FontData::from_owned(bytes).into());
    for family in fonts.families.values_mut(){family.push("cjk".into());}
    ctx.set_fonts(fonts);
    let full=ctx.run_ui(raw,|root|{
        let id=egui::LayerId::new(egui::Order::Foreground,egui::Id::new("pause"));
        mw_uipaint::paint_with_skin(&root.ctx().layer_painter(id),list,1.,egui::Vec2::ZERO,&mw_uipaint::FlatIcons,None);
    });
    let jobs=ctx.tessellate(full.shapes,1.);
    let mut pages=HashMap::new();
    let mut atlas=vec![];
    for (id,page) in full.textures_delta.set{
        assert!(page.pos.is_none());
        let egui::ImageData::Color(image)=page.image;
        pages.insert(id,[atlas.len() as u32,image.width() as u32,image.height() as u32]);
        atlas.extend(image.pixels.iter().map(|c|u32::from_le_bytes(c.to_array())));
    }
    let mut indices=vec![];
    let mut vertices=vec![];
    for job in jobs {
        let egui::epaint::Primitive::Mesh(m)=job.primitive else{continue};
        let base=(vertices.len()/12) as u32;
        indices.extend(m.indices.into_iter().map(|i|base+i));
        let clip=job.clip_rect;
        for v in m.vertices{
            vertices.extend([v.pos.x,v.pos.y,v.uv.x,v.uv.y].map(f32::to_bits));
            vertices.push(u32::from_le_bytes(v.color.to_array()));
            vertices.extend(pages[&m.texture_id]);
            vertices.extend([clip.min.x,clip.min.y,clip.max.x,clip.max.y].map(f32::to_bits));
        }
    }
    let n=indices.len() as u32;
    indices.append(&mut vertices);
    (atlas,indices,n)
}
pub fn render(dir:&Path,files:&[&str],size:[u32;2]){
    let [w,h]=size;
    let mut d=raw::Device::bind().unwrap();
    d.activate(0,size,0,&[],&json!({"advanced":false})).unwrap();
    for (i,name) in files.iter().enumerate(){
        let mut list=DrawList::default();
        list.cmds=serde_json::from_slice(&fs::read(dir.join(format!("{name}.json"))).unwrap()).unwrap();
        let (atlas,ui,count)=tessellate(&list,egui::vec2(w as f32,h as f32));
        let (mut view,id)=([[0.;4];24],i as u64+1);
        view[0]=[1.,0.,0.,0.];
        view[1]=[0.,1.,0.,0.];
        view[2]=[0.,0.,1.,200.];
        view[3]=[0.2,0.4,0.7,0.9];
        view[4]=[0.6,0.8,0.9,40.];
        view[5]=[0.4,0.8,0.45,90.];
        view[8]=[0.,count as f32,w as f32,h as f32];
        view[16]=view[0];view[17]=view[1];view[18]=[0.,0.,1.,0.];
        view[19]=[w as f32/h as f32,w as f32/h as f32,1.,1.];
        let pixels=vec![8,1,0,0,0,0,0,0,0xffffffff];
        let changes=[Patch::new(2,0,&pixels),Patch::new(3,0,&atlas)];
        d.submit_frame(Input{
            stamp:mw_scene::delivery::Stamp{world:1,sequence:id},changes:&changes,frame:id,
            sim_ms:id*20,capture:id,view,objects:&[],hand:&[],ui:&ui,lamps:&[],
        }).unwrap();
        let until=Instant::now()+Duration::from_secs(10);
        while d.poll_completed().unwrap().capture!=id {
            assert!(Instant::now()<until);
            std::thread::yield_now();
        }
        let mut out=vec![0;(w*h*4) as usize];
        d.pixels(id,&mut out).unwrap();
        let file=fs::File::create(dir.join(format!("{name}.png"))).unwrap();
        let mut encoder=png::Encoder::new(file,w,h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header().unwrap().write_image_data(&out).unwrap();
    }
}
