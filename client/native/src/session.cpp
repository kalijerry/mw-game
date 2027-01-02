#include "host.hpp"
#include "packs/package.hpp"
#include "core/Document.hpp"
#include "core/Digest.hpp"
#include "plans.hpp"
#include <algorithm>
#include <bit>

namespace desktop {
core::Document replacement(core::Document&&,const std::filesystem::path&,const std::string&);
namespace {
constexpr const char* names[] = {"vertices", "indices", "tiles", "atlas", "coverage",
                                 "frame", "objects", "hand", "ui", "lamps"};
using Json = nlohmann::json;
using Sizes = std::array<uint32_t, 10>;

Sizes requirements(const Stream& store, bool advanced) {
    Sizes sizes{};
    for (size_t i = 0; i < 5; ++i) {
        sizes[i] = uint32_t(store.memory[i]->bytes);
        sizes[i+5] = store.localSize[i];
    }
    sizes[5] = advanced ? sizeof(Advanced::frame) : sizeof(MwFrame::view);
    sizes[6] -= sizes[6] % 80;
    return sizes;
}
uint32_t rows(const MwFrame& f) {
    return uint32_t(std::max(f.view[7][0], f.view[7][1]));
}
// 透明记录从头连续排列，单独按它的数量取档，避免跟着不透明区块提交上万条空绘制。
// 起步 1024 条，之后按 2 的幂只增不减，重装计划的次数很少。
uint32_t glassRows(const MwFrame& f) {
    return std::bit_ceil(std::max(1024u, uint32_t(f.view[7][1])));
}
void ranges(Json& value, const std::vector<uint32_t>& capacities) {
    if (value.is_object()) {
        if (value.contains("index") && value.contains("count") && value.contains("first")) {
            auto width = capacities.at(value.at("index").get<size_t>());
            if (width) value["count"] = width;
        } else for (auto& child : value) ranges(child, capacities);
    } else if (value.is_array()) for (auto& child : value) ranges(child, capacities);
}

// 只在创建、调整尺寸或池增长时运行。所有动作、程序和扩展来自摘要已核对的本机模板。
// 在 Session 做完整契约校验之前，仅改局部可写文档中的形状和对应的完整视图。
void specialize(Json& graph, const Views& views, const Sizes& sizes, uint32_t slots, uint32_t glassSlots) {
    std::vector<uint32_t> capacities;
    for (auto& r : graph.at("resources")) {
        std::string name = r.at("name");
        uint32_t width = 0;
        for (size_t i = 0; i < sizes.size(); ++i) if (name == names[i]) width = sizes[i];
        if (name == "priorObjects") width = sizes[6];
        if (name == "solid" || name == "glass" || name == "sun" || name == "roofs" || name == "covers") width = slots * 20;
        if (name == "lighting") width = 16 + 20 * views.words[3] * views.eyes;
        if (r.at("format") != "buffer" && name != "shadow" && name != "roof" && name != "cloudGrid") {
            bool final=name=="display" || name=="upscaled" || name=="handDepth" ||
                       name=="sceneColor" || name=="withUi";
            auto size=final ? views.output : views.size;
            if (name=="halo" || name=="glints") size={(size.width+15)/16,(size.height+15)/16};
            if (name=="volume") size={(size.width+1)/2,(size.height+1)/2};
            if (name=="highlights" || name=="glow")
                size={(size.width+3)/4,(size.height+3)/4};
            r["width"]=size.width;
            r["height"]=size.height;
        }
        if (width) r["width"] = width;
        capacities.push_back(width);
    }
    for (auto& step : graph.at("steps")) {
        if (step.at("name")=="upscale0" || step.at("name")=="upscale1") step["config"]={views.percent};
        if (step.at("name") == "visibility") step["groups"][0] = slots / 64;
        if (step.contains("drawCount")) {
            const bool translucent = step.at("name") == "transparent" || step.at("name") == "rainCover";
            step["drawCount"] = translucent ? std::min(slots, glassSlots) : slots;
            step["instances"] = slots * 2;
        }
        ranges(step, capacities);
        // 写入端覆盖整个槽池，间接绘制只消费本次分配的命令前缀。
        if (step.contains("drawCount") && step.contains("indirect"))
            step["indirect"]["count"]=20u*step.at("drawCount").get<uint32_t>();
    }
}
}

bool Program::changed(const Stream& store, const MwFrame& f) const {
    return !session || widths != requirements(store, advanced.active) || rows(f) > slots || glassRows(f) > glass ||
        (advanced.active && advanced.query != (advanced.canTrace(f,store,advanced.quality,advanced.allow)));
}

void Program::install(const Views& views, const Stream& store, const MwFrame& f, VkFormat format) {
    static constexpr const char* plans[] = {"default", "stereo", "single", "inspect"};
    static constexpr const char* trusted[] = {default_digest, stereo_digest, single_digest, inspect_digest};
    unsigned index = (counters ? 2 : 0) + (dual ? 1 : 0);
    auto load = [&](const std::string& file, const char* digest) {
        auto doc = core::Document::read(folder / file, 4<<20, true);
        ensure(assets::hexDigest(std::as_bytes(std::span(doc.originalBytes()))) == digest,
               "Native plan or module manifest differs from local build");
        return doc;
    };
    auto sizes = requirements(store, advanced.active);
    auto count = std::max(slots, std::bit_ceil(rows(f)));
    ensure(count <= dev.props.limits.maxDrawIndirectCount, "Too many draw records");
    const auto transparent = std::max(glass, glassRows(f));
    auto installPlan = [&](std::string name, const char* digest) {
        auto doc = [&] {
            auto original=load(name+".ir.json",digest);
            if (bundle) original=bundle->graph(std::move(original),name);
            if (!live.contains(name)) return original;
            auto& [id,hash]=live.at(name);
            return replacement(std::move(original),folder/"live"/id/(name+".ir.json"),hash);
        }();
        // Document::root 只提供只读视图。doc 本身为本次加载独有的可写对象，此后立即移交。
        specialize(const_cast<Json&>(doc.root()), views, sizes, count, transparent);
        if (advanced.active) {
            auto& root=const_cast<Json&>(doc.root());
            if (!counters) {
                auto& out=root.at("outputs");
                std::erase_if(out.get_ref<Json::array_t&>(),[](const Json& o){return o.at("readback")==true;});
            }
            for (auto& s : root.at("steps")) if (s.at("name")=="frameGenerate")
                s["config"]={uint32_t(advanced.hwnd),uint32_t(advanced.hwnd>>32),uint32_t(advanced.vsync)};
            if (advanced.hdr) for (auto& r : root.at("resources"))
                if (r.at("name")=="display" || r.at("name")=="sceneColor" || r.at("name")=="withUi") {
                r["format"]="rgba16-float";
                r["semantic"]="linear";
            }
        }
        const auto batches = std::ranges::count_if(doc.root().at("steps"), [](const Json& step) {
            return step.at("op") == "graphics";
        });
        auto prepared = Session::prepare(std::move(doc));
        const BindingTarget target{"main", {prepared.plan(0).output("display"), format, views.output}};
        auto bound = prepared.targets(std::span(&target, 1));
        if (!session) session = std::make_unique<Session>(dev, bound);
        else session->replace(bound);
        drawBatches = uint32_t(batches);
    };
#ifdef MW_ADVANCED
    if (advanced.active) {
        advanced.query=advanced.canTrace(f,store,advanced.quality,advanced.allow);
        if (!advanced.query) advanced.scene.reset();
        advanced.hdr=format==VK_FORMAT_R16G16B16A16_SFLOAT;
#ifdef MW_RECONSTRUCTION
        if (advanced.upscale && advanced.generate) load("reconstruction/pass.json",pass_digest);
        else if (advanced.upscale) load("reconstruction/sr.json",sr_digest);
        else if (advanced.generate) load("reconstruction/fg.json",fg_digest);
#endif
        installPlan(advanced.variant(dual,advanced.query),advanced.planDigest(dual));
        if (advanced.upscale || advanced.generate) {
            auto library=GetModuleHandleW(L"mw_reconstruct.dll");
            advanced.setFrame=library ? reinterpret_cast<SetLightingFrame>(
                GetProcAddress(library,"mwLightingFrame")) : nullptr;
            ensure(advanced.setFrame,"No reconstruction frame port");
        }
    }
#endif
    if (extension) {
        try {
#ifdef MW_SAMPLE
            load("sample/pass.json", manifest_digest);
            static constexpr const char* modules[] = {
                sample_default_digest, sample_stereo_digest, sample_single_digest, sample_inspect_digest};
            installPlan(std::string("sample_")+plans[index], modules[index]);
#else
            throw std::runtime_error("Sample is not part of this build");
#endif
        } catch (const std::exception& e) {
            std::fprintf(stderr, "Native sample unavailable, using built-in plan (%s)\n", e.what());
            extension = false;
        }
    }
    if (!extension && !advanced.active) installPlan(plans[index], trusted[index]);
    session->enableTiming();
    unit = session->unit("main");
    values.resize(advanced.active ? 16-size_t(advanced.upscale) : 10);
    if (advanced.active) advanced.initial(dev,views,*session,unit,values);
    for (size_t i = 0; i < 10; ++i) {
        values[i].source = session->source(std::string("main/") + names[i]);
        values[i].input.port = session->plan(unit).input(names[i]);
    }
    widths = sizes;
    slots = count;
    glass = transparent;
}

Receipt Program::execute(Flight& slot, const Stream& store, const MwFrame& f, Destination dst, uint64_t serial,
                         gpu::RayScene::View acceleration) {
    for (size_t i = 0; i < (advanced.active ? 11 : 10); ++i) {
        const bool local = i >= 5;
        auto b = i==10 ? slot.prior : local ? slot.local[i-5] : store.memory[i];
        auto& in = values[i].input;
        in.lease = b;
        in.view = {b->handle, 0, widths[i==10 ? 6 : i], b->usage, {}, b->identity};
        const gpu::Access access = local ?
            gpu::Access{VK_PIPELINE_STAGE_2_HOST_BIT, VK_ACCESS_2_HOST_WRITE_BIT} :
            gpu::Access{VK_PIPELINE_STAGE_2_COPY_BIT, VK_ACCESS_2_TRANSFER_WRITE_BIT};
        in.producer = {dev.graphQueue(), access, local ? serial : store.versions[i],
                       b->identity, 1, local ? Point{} : store.writes[i]};
        in.select = Select::Submitted;
    }
    Presentation output{unit, dst};
    Sample sample{1, f.delta.world + 1, serial, std::chrono::duration<double>(Clock::now().time_since_epoch()).count()};
    Pulse pulse{sample, values};
    pulse.destinations = std::span(&output, 1);
    SceneValue ray{};
    if (advanced.query) {
        ray.unit=unit;
        ray.scene={session->plan(unit).accelerationInput("scene"),std::move(acceleration)};
        pulse.acceleration=std::span(&ray,1);
    }
    try {
        if (advanced.setFrame) advanced.setFrame(&slot.reconstruction,LightingStage::Record);
        session->advance(pulse);
    }
    catch (...) {
        if (advanced.setFrame) advanced.setFrame(nullptr,LightingStage::End);
        throw;
    }
    if (advanced.setFrame) advanced.setFrame(nullptr,LightingStage::End);
    ensure(output.accepted.has_value(), "Render submission was not accepted");
    if (advanced.active) {
        advanced.publish(*session,unit,*output.accepted,values);
        advanced.accept(f);
    }
    return *output.accepted;
}
}
