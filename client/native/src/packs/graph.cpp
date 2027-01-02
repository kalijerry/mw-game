#include "package.hpp"
#include "plans.hpp"
#include "core/Words.hpp"
#include "core/Digest.hpp"
#include <spirv-tools/libspirv.h>

namespace desktop {
core::Document replacement(core::Document&&,const std::filesystem::path&,const std::string&);
}
namespace desktop::packs {
namespace {
using T=std::map<std::string,std::string>;
T variants(bool advanced) {
#ifdef MW_ADVANCED
    if (advanced) return {{"aurora",aurora_digest},{"aurora_pair",aurora_pair_digest},
        {"aurora_raster",aurora_raster_digest},{"aurora_pair_raster",aurora_pair_raster_digest}};
#endif
    return {{"default",default_digest},{"single",single_digest},{"stereo",stereo_digest},{"inspect",inspect_digest}};
}

struct Validation {
    Locks& locks;
    std::set<std::string> seen;
    size_t total{};
    spv_context context=spvContextCreate(SPV_ENV_VULKAN_1_4);
    ~Validation() { spvContextDestroy(context); }
    void check(const fs::path& root,const Json& graph) {
        for (const auto& step:graph.at("steps")) for (auto key:{"kernel","vertex","fragment"}) {
            if (!step.contains(key)) continue;
            auto hash=step.at(key).at("module").get<std::string>();
            if (!seen.insert(hash).second) continue;
            ensure(context && seen.size()<=160 && hash.size()==64 &&
                hash.find_first_not_of("0123456789abcdef")==hash.npos,"Invalid shader identity");
            auto path=root/".studio"/"renderer"/(hash+".spv");
            locks.open(path);
            size_t size=fs::file_size(path);
            total+=size;
            ensure(size<=8u<<20 && total<=96u<<20,"Shader storage budget exceeded");
            auto words=readShader(path,hash,key);
            spv_diagnostic error{};
            auto status=spvValidateBinary(context,words.data(),words.size(),&error);
            std::unique_ptr<spv_diagnostic_t,decltype(&spvDiagnosticDestroy)> cleanup(error,&spvDiagnosticDestroy);
            if (status!=SPV_SUCCESS) throw std::runtime_error("Invalid shader "+hash.substr(0,10)+
                (error && error->error ? std::string(": ")+error->error : ""));
        }
    }
};

void palette(Json& graph,unsigned slot,const std::string& manifest) {
    auto& list=graph.at("resources");
    auto& steps=graph.at("steps");
    auto name=slot ? "horizon" : "palette";
    auto item=std::ranges::find_if(list,[&](auto& r){return r.at("name")==name;});
    ensure(item!=list.end() && item->at("width")==16 && item->erase("initial")==1,"Invalid palette port");
    Json view={{"index",item-list.begin()},{"mip",0},{"first",0},{"count",16}};
    Json port={{"name","palette"},{"access","write"},{"view",view}};
    Json ext={{"name","palette"},{"manifest",manifest},{"contract",1},{"configVersion",1},
        {"views",{{"mode","independent"},{"history",false},{"maxBatch",1}}}};
    auto id=slot ? "horizonPalette" : "skyPalette";
    Json op={{"op","external"},{"name",id},{"instance",id},{"extension",ext},{"batchWidth",1},
        {"config",Json::array()},{"bindings",Json::array({Json{{"ports",Json::array({port})}}})}};
    auto before=std::ranges::find_if(steps,[](auto& step){return step.at("name")=="visibleTiles";});
    ensure(before!=steps.end(),"No compatible sky input");
    steps.insert(before,op);
}
}

Json planList(bool advanced) {
    return variants(advanced);
}
void Bundle::prepare(const fs::path& builtin,const Json& input) {
    bool advanced=input.at("advanced");
    bool reconstruction=input.value("sr",false) || input.value("fg",false);
    if (reconstruction) {
        ensure(advanced,"Unexpected reconstruction request");
        auto meta=scan(locks,builtin,"reconstruction/pass.json",true);
        ensure(meta.at("digest")==input.at("approval"),"Reconstruction approval no longer matches");
    }
    if (!input.contains("folder")) return;
    ensure(!reconstruction,"Custom shader plans cannot redirect reconstruction");
    root=utf8Path(input.at("folder").get<std::string>());
    locks.open(root/"lighting.json");
    auto pack=core::Document::read(root/"lighting.json",65536);
    ensure(pack.root()==input.at("pack"),"Pack changed before activation");
    plans=input.at("plans");
    for (const auto& item:input.at("modules")) {
        unsigned slot=item.at("slot");
        auto manifest=item.at("manifest").get<std::string>();
        ensure(!advanced && slot<2 && modules.emplace(slot,manifest).second,"Incompatible palette request");
        auto meta=scan(locks,root,manifest,false);
        ensure(meta.at("digest")==item.at("approval"),"Palette approval no longer matches");
    }
    auto expected=variants(advanced);
    ensure(plans.is_object() && (plans.empty() || plans.size()==expected.size()),"Incomplete plan set");
    Validation validation{locks};
    for (auto& [name,digest]:expected) {
        auto file=name+".ir.json";
        auto doc=core::Document::read(builtin/file,4<<20,true);
        ensure(assets::hexDigest(std::as_bytes(std::span(doc.originalBytes())))==digest,"Built-in plan changed");
        if (!plans.empty()) {
            ensure(plans.contains(name),"Missing plan variant");
            locks.open(root/file);
        }
        auto candidate=graph(std::move(doc),name);
        validation.check(root,candidate.root());
        // 在任何实例激活前，先解析全部变体、反射端口和资源范围。
        Session::prepare(std::move(candidate));
    }
}

core::Document Bundle::graph(core::Document&& original,const std::string& variant) const {
    if (root.empty()) return std::move(original);
    if (!plans.empty())
        original=replacement(std::move(original),root/(variant+".ir.json"),plans.at(variant));
    auto graph=std::move(original).take();
    for (const auto& [slot,manifest]:modules) palette(graph,slot,manifest);
    // 文档路径决定着色器缓存和清单的根。内容只来自已核对过布局的图。
    auto local=core::Document::read(root/"lighting.json",65536);
    const_cast<Json&>(local.root())=std::move(graph);
    return local;
}
}
