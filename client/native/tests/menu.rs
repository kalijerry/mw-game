//! Windows x64 光影菜单与真实渲染宿主走查。独立编译，不向游戏加入代为授权的入口。
#![allow(dead_code)]
#[path="../../desktop/src/render_host/native/abi.rs"]
mod raw;
mod menu_paint;
#[path="../../desktop/src/render_host/native/lighting/mod.rs"]
mod lighting;
use mw_ui::{Button,DrawCmd,DrawList,Key,Settings,UiAction,UiEvent,menu::Menu,
    i18n::tr,shader_packs::{EditorUpdate,PackIntent,ConfigAction,GrantState}};
use serde_json::{Value,json};
use std::{path::{Path,PathBuf},fs};
type Result<T>=std::result::Result<T,String>;
const SIZE:[u32;2]=[960,720];
const HIGH:&str="builtin:advanced";
const LIGHT:&str="builtin:light";

fn root()->PathBuf{std::env::args_os().nth(1).map(PathBuf::from).unwrap()}
mod storage {
    use super::*;
    pub fn directory()->Result<PathBuf>{Ok(root().join("prefs"))}
    pub fn open_folder(path:&Path)->Result<()>{assert!(path.is_dir());Ok(())}
}
mod abi {
    use super::*;
    pub(super) use raw::Reply;
    pub(super) struct Device {
        pub inner:raw::Device,
        pub pick:Option<PathBuf>,
        pub starts:Vec<Value>,
    }
    impl Device {
        pub fn bind()->Result<Self>{Ok(Self{inner:raw::Device::bind()?,pick:None,starts:vec![]})}
        pub fn query(&mut self,v:Value)->Result<Value>{
            if v["op"]=="folder" { return Ok(json!(self.pick.take().unwrap())); }
            let mut info=self.inner.query(v.clone())?;
            if v["op"]=="features" {info["local"]=json!(root().join("user"));}
            Ok(info)
        }
        pub fn close(&mut self)->Result<()> {self.inner.close()}
        pub fn activate(&mut self,window:u64,size:[u32;2],flags:u32,mask:&[u8],p:&Value)->Result<Reply>{
            self.starts.push(p.clone());
            self.inner.activate(window,size,flags,mask,p)
        }
        pub fn tune(&mut self,p:&Value)->Result<Reply>{self.inner.tune(p)}
    }
}

struct Walk {
    device:abi::Device,
    lighting:lighting::Lighting,
    flags:u32,
    ui:Menu,
}
impl Walk {
    fn new()->Self{
        let (device,r,lighting)=lighting::Lighting::start(0,SIZE,0,&[]).unwrap();
        let mut s=Settings::default();
        s.active_backend=Some("Vulkan (native)".to_owned());
        s.graphics_backend=mw_ui::settings::GraphicsBackend::NativePipeline;
        let ui=Menu::new((960.,720.),s);
        let mut w=Self{device,lighting,flags:r.flags,ui};
        assert_eq!(w.flags & (64|128|2048),0);
        w.refresh(None);
        for key in ["ui.menu.settings","settings.tab.lighting","shaderpack.open"]{w.click(&tr(key));}
        w
    }
    fn state(&mut self,intent:Option<PackIntent>)->EditorUpdate{
        let mut ctx=lighting::Context::new(&mut self.device,0,SIZE,0,&[]);
        let v=self.lighting.interact(&mut ctx,self.flags,intent);
        if let Some(reply)=ctx.reply {self.flags=reply.flags;}
        if !v.message.is_empty(){println!("{}",v.message);}
        v
    }
    fn refresh(&mut self,intent:Option<PackIntent>){
        let state=self.state(intent);
        self.ui.update_shader_packs(state);
    }
    fn event(&mut self,e:UiEvent){
        for action in self.ui.event(&e){
            if let UiAction::ShaderPack(v)=action {self.refresh(Some(v));}
        }
    }
    fn draw(&self)->DrawList{
        let mut list=DrawList::default();
        self.ui.draw(&mut list);
        list
    }
    fn record(&self,name:&str){
        fs::write(root().join(format!("{name}.json")),serde_json::to_vec(&self.draw().cmds).unwrap()).unwrap();
    }
    fn find(&self,label:&str)->Option<(f32,f32)>{
        self.draw().cmds.iter().find_map(|c|match c{
            DrawCmd::Text{x,y,text,..} if text==label=>Some((*x,*y+6.)),_=>None
        })
    }
    fn point(&mut self,x:f32,y:f32){
        self.event(UiEvent::Move{x,y});
        self.event(UiEvent::Press{button:Button::Left,shift:false});
        self.event(UiEvent::Release{button:Button::Left});
    }
    fn pos(&self,label:&str)->(f32,f32){
        self.find(label).unwrap_or_else(||{
            let labels:Vec<_>=self.draw().cmds.into_iter().filter_map(|c|if let DrawCmd::Text{text,..}=c{Some(text)}else{None}).collect();
            panic!("{label} / {labels:?}");
        })
    }
    fn click(&mut self,label:&str){let(x,y)=self.pos(label);self.point(x,y);}
    fn field(&mut self,label:&str){
        for _ in 0..6 {
            if let Some((_,y))=self.find(label){self.point(829.,y);return}
            self.event(UiEvent::Move{x:720.,y:471.});
            self.event(UiEvent::Scroll(1));
        }
        self.pos(label);
    }
    fn config(&mut self,key:&str,action:ConfigAction){
        self.refresh(Some(PackIntent::Configure{pack:key.into(),action}))
    }
    fn set(&mut self,key:&str,field:&str,tick:u16){
        self.config(key,ConfigAction::Set{field:field.into(),tick})
    }
}

fn main() {
    assert!(root().is_absolute());
    assert!(root().join("walk.marker").is_file());
    if std::env::args().nth(2).as_deref()==Some("paint"){
        menu_paint::render(&root(),&["menu","first","enabled","libraries"],SIZE);
        return
    }
    let mut w=Walk::new();
    w.record("menu");
    w.pos(&tr("shaderpack.config.quality"));
    assert_ne!(tr("shaderpack.config.q0"),"shaderpack.config.q0");
    w.field(&tr("shaderpack.config.sr"));
    w.record("first");
    w.pos(&tr("shaderpack.choice.session"));
    assert_eq!(w.device.starts.len(),1);
    w.event(UiEvent::Key(Key::Escape));
    assert_eq!(w.device.starts.len(),1);
    w.field(&tr("shaderpack.config.sr"));
    w.event(UiEvent::Key(Key::Enter));
    assert_eq!(w.flags&64,0);
    w.field(&tr("shaderpack.config.sr"));
    w.click(&tr("shaderpack.choice.session"));
    assert_ne!(w.flags&64,0);
    w.record("enabled");
    w.set(HIGH,"sr",0);
    w.set(HIGH,"sr",1);
    assert_ne!(w.flags&64,0);
    assert!(w.find(&tr("shaderpack.choice.session")).is_none());
    w.set(HIGH,"percent",41);
    w.set(HIGH,"output",2);
    w.set(HIGH,"quality",5);
    w.config(HIGH,ConfigAction::Save);
    let data:Value=serde_json::from_slice(&fs::read(root().join("prefs/lighting-v1.json")).unwrap()).unwrap();
    let v=&data["profiles"][HIGH];
    assert_eq!(v["output"],json!([1280,720]));
    assert_eq!(v["percent"],75);
    assert_eq!(v["quality"],5);
    w.click(&tr("shaderpack.tab.native"));
    w.record("libraries");
    w.click(&tr("shaderpack.button.revoke"));
    assert_eq!(w.flags&64,0);
    w.click(&tr("shaderpack.button.review"));
    w.click(&tr("shaderpack.choice.remember"));
    assert_eq!(w.flags&64,0);
    w.click(&tr("shaderpack.tab.effects"));
    w.set(HIGH,"sr",1);
    assert_ne!(w.flags&64,0);
    drop(w);
    let mut w=Walk::new();
    w.refresh(Some(PackIntent::Use(HIGH.into())));
    assert_ne!(w.flags&64,0);
    w.refresh(Some(PackIntent::RevokeAll));
    assert_eq!(w.flags&64,0);
    w.device.pick=Some(root());
    w.config(HIGH,ConfigAction::Export);
    let folder=root().join("lighting-001");
    let exported=fs::read_to_string(folder.join("lighting.json")).unwrap();
    assert!(!exported.contains("approval") && !exported.contains("sha256") && !exported.contains(":\\"));
    w.device.pick=Some(folder.clone());
    w.refresh(Some(PackIntent::Add));
    w.refresh(Some(PackIntent::Use("local:lighting-001".into())));
    assert_eq!(w.state(None).view.in_use.as_deref(),Some("local:lighting-001"));
    w.refresh(Some(PackIntent::Use(LIGHT.into())));
    w.device.pick=Some(root());
    w.config(LIGHT,ConfigAction::Example);
    w.device.pick=Some(root().join("lighting-example-001"));
    w.refresh(Some(PackIntent::Add));
    w.refresh(Some(PackIntent::Use("local:lighting-example-001".into())));
    assert_eq!(w.state(None).view.in_use.as_deref(),Some("local:lighting-example-001"));
    w.config(HIGH,ConfigAction::Reset);
    w.device.pick=Some(folder);
    w.config(HIGH,ConfigAction::Import);
    let snap=w.state(None);
    assert_eq!(snap.forms[HIGH].groups[0].fields[0].tick,5);
    assert_eq!(snap.view.packs[0].libraries[0].grant,GrantState::NotAsked);
    w.refresh(Some(PackIntent::Unregister("local:lighting-001".into())));
    assert!(root().join("lighting-001/lighting.json").is_file());
    println!("光影菜单及设备切换已通过");
}
