// 仅本机开发构建读取显式发布的请求，不监视 DLL 或玩家目录。
#include "host.hpp"
#include "core/Document.hpp"
#include "core/Digest.hpp"
#include <algorithm>
#include <bit>
#include <fstream>

namespace desktop {
using Json=nlohmann::json;
namespace {
bool hex(std::string_view s,size_t length) {
    return s.size()==length && s.find_first_not_of("0123456789abcdef")==s.npos;
}
using Overrides=decltype(Advanced::look);
constexpr std::string_view controls[]={
    "cloudAmount","cloudSpeed","fogDensity","shafts","stars","nebula","aurora","rainbow",
    "waveSlope","caustics","puddles","rain","bounce","reflection","emission","lampHaze",
    "bloom","glare","vignette","saturation","sharpen","contrast","sun","moon",
    "wind","particles","underwater","grain","aperture","focus","shutter","aberration",
    "relief","normal","parallax","anisotropy","foam","waterFog","waveSpeed","ripples",
    "ambient","contact","flicker","handLight","cloudShadow","caveFog","silver","nightShafts"
};
static_assert(std::size(controls)==std::tuple_size_v<Overrides>);
Json describeLook(const Overrides& values) {
    Json result=Json::object();
    for (size_t i=0;i<values.size();i++) if (values[i]>=0.f) result[std::string(controls[i])]=values[i];
    return result;
}
Overrides changes(const Json& request,Overrides values) {
    if (request.value("defaults",false)) values.fill(-1.f);
    if (!request.contains("look")) return values;
    const auto& table=request.at("look");
    ensure(table.is_object(),"Invalid lighting controls");
    for (auto& [key,value] : table.items()) {
        auto where=std::find(std::begin(controls),std::end(controls),key);
        ensure(where!=std::end(controls),"Unknown lighting control");
        float number=value.is_null() ? -1.f : value.get<float>();
        ensure(value.is_null() || (number>=0.f && number<=2.f),"Lighting controls must be in [0,2]");
        values[where-std::begin(controls)]=number;
    }
    return values;
}
void normalize(Json& root) {
    // 热改只允许更换着色器与有限的预设常量。接口、外部程序、尺寸与分配预算沿用本机构建。
    for (auto& step : root.at("steps")) {
        if (step.at("op")=="external") continue; // 外部步骤逐字段比较，不允许更换模块或端口。
        for (auto name : {"kernel","vertex","fragment"}) if (step.contains(name)) {
            auto& hash=step.at(name).at("module");
            ensure(hex(hash.get<std::string>(),64),"Invalid shader module");
            hash="";
        }
    }
    for (auto& resource : root.at("resources")) if (resource.at("name")=="quality") {
        auto& words=resource.at("initial");
        ensure(words.size()==48+std::size(controls)+8,"Invalid preset table");
        constexpr float limit[]={4,192,40,32,16,3,32,.75f};
        for (size_t i=0;i<words.size();i++) {
            float x=std::bit_cast<float>(words[i].get<uint32_t>());
            if (i>=48+std::size(controls)) {
                ensure(x>=0 && x<=3 && x==float(int(x)),"Diffuse depth exceeds budget");
                continue;
            }
            ensure(x>=0 && x<=(i<48 ? limit[i%8] : 2.f),"Preset exceeds sample or distance budget");
            if (i<48 && i%8!=7) ensure(x==float(int(x)),"Invalid discrete preset");
        }
        words=nullptr;
    }
}
void reply(const std::filesystem::path& folder,const std::string& id,Json data) {
    if (!hex(id,32)) return;
    auto tmp=folder/(id+".pending");
    std::ofstream file(tmp);
    file << data.dump() << '\n';
    file.close();
    if (file) std::filesystem::rename(tmp,folder/(id+".json"));
}
}

core::Document replacement(core::Document&& original,const std::filesystem::path& path,const std::string& digest) {
    auto doc=core::Document::read(path,4<<20,true);
    ensure(assets::hexDigest(std::as_bytes(std::span(doc.originalBytes())))==digest,"Live plan digest mismatch");
    auto trusted=original.root(), proposed=doc.root();
    normalize(trusted);
    normalize(proposed);
    ensure(trusted==proposed,"Layout or resource budget changed, rebuild the host");
    // 根目录仍指向已核对的本地构建，live 子目录没有模块搜索权。
    const_cast<Json&>(original.root())=std::move(doc).take();
    return std::move(original);
}

void Advanced::tune(const Json& input) {
    ensure(active,"No active advanced lighting pack");
    unsigned level=input.at("quality"), mode=input.at("debug");
    float ev=input.at("exposure");
    bool ray=input.at("ray"), temporal=input.at("taa"), filter=input.at("denoise");
    auto next=changes(input,look);
    ensure(level<=5 && mode<=22 && ev>=.125f && ev<=8.f,"Invalid lighting settings");
    overrides=describeLook(next).dump();
    quality=level; debug=mode; exposure=ev; allow=ray; taa=temporal; denoise=filter;
    look=next;
    history=false;
    ordinal=0;
    invalid="tune";
    ++revision;
}
void Advanced::appearance() {
    look.fill(-1.f);
    if (const char* option=std::getenv("MW_NATIVE_LOOK");option && *option) {
        ensure(std::string_view(option).size()<=2048,"Lighting options too long");
        look=changes({{"look",Json::parse(option)}},look);
    }
    overrides=describeLook(look).dump();
}

void Host::reload(Flight& slot,const MwFrame& f) {
    auto& a=program.advanced;
    if (!a.active || !a.developer || Clock::now()<a.nextPoll) return;
    a.nextPoll=Clock::now()+std::chrono::milliseconds(150);
    auto folder=program.folder/"live";
    auto path=folder/"request.json";
    std::error_code ec;
    auto stamp=std::filesystem::last_write_time(path,ec);
    if (ec || stamp==a.checked) return;
    a.checked=stamp;
    std::string id;
    Json response;
    try {
        auto request=core::Document::read(path,4096,true);
        auto& r=request.root();
        id=r.at("id").get<std::string>();
        ensure(hex(id,32),"Invalid live request");
        if (std::filesystem::exists(folder/(id+".json"))) return;
        if (r.value("inspect",false)) {
            a.inspection=id;
            return;
        }
        if (r.value("status",false)) {
            reply(folder,id,{{"accepted",true},{"variant",a.variant(program.dual,a.query)},
                {"quality",a.quality},{"query",a.query},{"capable",stream.query},{"hdr",a.hdr},
                {"sr",a.upscale},{"fg",a.generate},{"debug",a.debug},{"exposure",a.exposure},
                {"taa",a.taa && !a.upscale},{"taa_preference",a.taa},{"denoise",a.denoise},
                {"serial",slot.serial},{"gpu_serial",report.gpu_serial},{"gpu_ms",report.gpu_ms},
                {"internal",{views.size.width,views.size.height}},{"output",{views.output.width,views.output.height}},
                {"revision",a.revision},{"look",describeLook(a.look)},{"counters",program.counters},{"device_bytes",deviceBytes(dev)}});
            return;
        }
        auto look=changes(r,a.look);
        auto overrides=describeLook(look).dump();
        auto level=r.value("quality",int(a.quality)), mode=r.value("debug",int(a.debug));
        auto exposure=r.value("exposure",a.exposure);
        bool allow=r.value("query",int(a.allow))!=0;
        bool denoise=r.value("denoise",int(a.denoise))!=0, taa=r.value("taa",int(a.taa))!=0;
        ensure(level>=0 && level<=5 && mode>=0 && mode<=22 && exposure>=.125f && exposure<=8.f,
               "Invalid quality, debug mode or exposure");
        ensure(!r.contains("query") || !allow || stream.query,"Restart with ray queries enabled");
        bool want=a.canTrace(f,stream,level,allow);
        bool compile=r.contains("sha256");
        auto started=Clock::now();
        bool rebuild=compile || want!=a.query;
        uint64_t before=0, overlap=0;
        if (rebuild) {
            before=deviceBytes(dev);
            Program candidate{dev};
            candidate.counters=program.counters;
            candidate.dual=program.dual;
            candidate.slots=program.slots;
            candidate.folder=program.folder;
            candidate.bundle=program.bundle;
            candidate.live=program.live;
            auto& next=candidate.advanced;
            next.active=true;
            next.upscale=a.upscale;
            next.generate=a.generate;
            next.hwnd=a.hwnd;
            next.vsync=a.vsync;
            next.allow=allow;
            next.quality=level;
            if (compile) {
                std::string name=a.variant(program.dual,want);
                ensure(r.at("variant")==name,"Select the running eye and query variant");
                auto hash=r.at("sha256").get<std::string>();
                ensure(hex(hash,64),"Invalid plan digest");
                candidate.live[name]={id,hash};
            }
            candidate.install(views,stream,f,display.format);
            overlap=deviceBytes(dev);
            retireAll(true,&slot);
            program.session.swap(candidate.session);
            program.values.swap(candidate.values);
            program.live.swap(candidate.live);
            program.unit=candidate.unit;
            program.drawBatches=candidate.drawBatches;
            a.query=next.query;
            a.setFrame=next.setFrame;
            a.blank=std::move(next.blank);
            if (!a.query) {
                a.scene.reset();
                for (auto& flight : flights) flight.scene.reset();
            }
        }
        a.allow=allow;
        a.quality=level;
        a.look=look;
        a.overrides=std::move(overrides);
        ++a.revision;
        a.invalid=compile ? "reload" : "tune";
        a.debug=mode;
        a.exposure=exposure;
        a.denoise=denoise;
        a.taa=taa;
        a.history=false;
        a.ordinal=0;
        response={{"accepted",true},{"serial",slot.serial},{"query",a.query},{"quality",level},
                  {"variant",a.variant(program.dual,a.query)},{"debug",mode},{"exposure",exposure},
                  {"revision",a.revision},{"look",describeLook(a.look)},{"taa",taa && !a.upscale},{"taa_preference",taa},{"denoise",denoise}};
        if (rebuild) {
            response["replace_ms"]=elapsed(started);
            response["before_bytes"]=before;
            response["overlap_bytes"]=overlap;
            response["after_bytes"]=deviceBytes(dev);
        }
    } catch (const std::exception& e) {
        std::fprintf(stderr,"Lighting change rejected: %s\n",e.what());
        response={{"accepted",false},{"reason",e.what()}};
    }
    try { reply(folder,id,response); }
    catch (...) { std::fprintf(stderr,"Cannot write lighting receipt\n"); }
}

// 上游只允许检查最近提交的图。按显式请求截取记录，不回读图像或阻塞设备。
void Host::inspect(Flight& slot) noexcept {
    auto id=std::exchange(program.advanced.inspection,{});
    try {
        auto data=program.session->inspection(program.unit,*slot.rendered);
        reply(program.folder/"live",id,{{"accepted",true},{"serial",slot.serial},
              {"frame",slot.frame},{"recording",Json::parse(data)}});
    } catch (const std::exception& e) {
        std::fprintf(stderr,"Frame inspection unavailable: %s\n",e.what());
    }
}
}
