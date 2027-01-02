// 单队列发布。与光栅共享常驻缓冲，实例索引指向本次提交的对象行。
#include "ray_layout.hpp"
#include <algorithm>
#include <cstring>
#include <tuple>

namespace desktop {
void Stream::track(const MwDelta& delta) {
    if (world != delta.world) {
        positions.clear();
        topology.clear();
    }
    for (auto& patch : items<MwPatch>(delta.patches)) {
        if (patch.pool > MW_INDICES) continue;
        auto& ranges = patch.pool == MW_VERTICES ? positions : topology;
        uint32_t first = patch.offset / 4, count = uint32_t(patch.source.bytes / 4);
        auto a = ranges.lower_bound(first);
        if (a != ranges.begin()) {
            auto prev = std::prev(a);
            if (prev->first + prev->second.count > first) a = prev;
        }
        ranges.erase(a, ranges.lower_bound(first + count));
        uint32_t largest = 0;
        if (patch.pool == MW_INDICES)
            largest = std::ranges::max(items<uint32_t>(patch.source));
        ranges.emplace(first, Range{count,largest,versions[patch.pool]});
    }
}

bool Advanced::canTrace(const MwFrame& f,const Stream& store,unsigned level,bool allowed) const {
    if (!active || !allowed || level<2 || !store.query || f.view[7][0]>=16777216) return false;
    auto solids=items<Record>(f.objects).first(size_t(f.view[7][0]));
    return std::ranges::any_of(solids,[](const Record& r){ return r.length && gpu::validTransform(r.transform); });
}

using namespace gpu;
using namespace rays;

struct Hierarchy {
    Graph graph;
    Resources pool;
    std::unique_ptr<RayScene> root;
    Layout layout;
    Point pending{};
    uint64_t owner{};
    Pieces pieces;
    std::unique_ptr<Hierarchy> additions;
    explicit Hierarchy(Device& d) : graph(d.graphQueue()),pool(d,1) {}
    void allocate(Device& d,const Layout& input,RayBudget budget) {
        std::vector<RayMesh> meshes;
        for (auto& m : input.shapes) meshes.push_back({m.count,20,m.length,false});
        auto instances=input.instances();
        root=std::make_unique<RayScene>(d,pool,meshes,instances,input.mapping,
                                       RayGeometry::Deforming,budget);
    }
    void retire(uint64_t serial) {
        if (!pending || owner!=serial) return;
        ensure(pool.retire(0),"AS build not retired");
        if (additions) {
            additions->retire(serial);
            additions.reset();
        }
        pending={};
        graph.reset();
    }
    void record(Device& d, Flight& slot, const Stream& store, Layout next, bool fresh,
                const Hierarchy* previous=nullptr,bool child=false) {
        bool shared=false;
#ifdef MW_SHARED_GEOMETRY
        if (fresh && previous && previous->layout.world==next.world) {
            Layout missing;
            shared=pieces.reuse(previous->layout,previous->pieces,*previous->root,next,missing);
            if (shared && !missing.shapes.empty()) {
                additions=std::make_unique<Hierarchy>(d);
                additions->record(d,slot,store,std::move(missing),true,nullptr,true);
                pieces.append(*additions->root,additions->layout.shapes.size());
            }
        }
#endif
        if (fresh && !shared) allocate(d,next,store.rayBudget);
        graph.reset();
        if (!shared) pool.begin(graph,0);
        try {
            if (shared) {
#ifdef MW_SHARED_GEOMETRY
                root=pieces.join(d,pool,graph,next,store.rayBudget);
                slot.topBuilds=1;
#endif
            } else if (!fresh && layout.revisions==next.revisions) {
                root->refit(graph,next.transforms);
                slot.refits=1;
            } else {
                auto import=[&](size_t i) {
                    auto b=store.memory[i];
                    BufferView view{b->handle,0,b->bytes,b->usage,{},b->identity};
                    Producer from{d.graphQueue(),{VK_PIPELINE_STAGE_2_COPY_BIT,VK_ACCESS_2_TRANSFER_WRITE_BIT},
                                  store.versions[i],b->identity,1,store.writes[i]};
                    return pool.external(view,from,b);
                };
                auto v=import(0), t=import(1);
                std::vector<RayStreams> input;
                for (auto& m : next.shapes) {
                    input.push_back({{v,Use::BuildInput,4ull*m.vertex,20ull*m.count},
                                     Binding{t,Use::BuildInput,4ull*m.index,4ull*m.length}});
                }
                if (fresh) {
                    root->build(graph,input);
                    if (!child) slot.topBuilds=1;
                } else {
                    root->update(graph,input,next.transforms);
                    slot.refits=1;
                }
                (fresh ? slot.builds : slot.updates)=uint32_t(input.size());
            }
            auto cmd=child ? slot.parts : slot.build;
            VkCommandBufferBeginInfo info{VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO};
            info.flags=VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT;
            check(vkBeginCommandBuffer(cmd,&info),"Begin AS build");
            if (slot.measured && !additions) {
                if (!slot.buildClock) {
                    VkQueryPoolCreateInfo ci{VK_STRUCTURE_TYPE_QUERY_POOL_CREATE_INFO};
                    ci.queryType=VK_QUERY_TYPE_TIMESTAMP;
                    ci.queryCount=2;
                    check(vkCreateQueryPool(d.dev,&ci,nullptr,&slot.buildClock),"AS timestamps");
                }
                vkCmdResetQueryPool(cmd,slot.buildClock,0,2);
                vkCmdWriteTimestamp2(cmd,VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT,slot.buildClock,0);
            }
            graph.record(cmd);
            if (!shared && fresh) {
                // 同队列上的后续顶层图可直接引用本次底层批次，计算查询也要看到这些写入。
                VkMemoryBarrier2 b{VK_STRUCTURE_TYPE_MEMORY_BARRIER_2};
                b.srcStageMask=VK_PIPELINE_STAGE_2_ACCELERATION_STRUCTURE_BUILD_BIT_KHR;
                b.srcAccessMask=VK_ACCESS_2_ACCELERATION_STRUCTURE_WRITE_BIT_KHR;
                b.dstStageMask=b.srcStageMask|VK_PIPELINE_STAGE_2_COMPUTE_SHADER_BIT;
                b.dstAccessMask=VK_ACCESS_2_ACCELERATION_STRUCTURE_READ_BIT_KHR;
                VkDependencyInfo dep{VK_STRUCTURE_TYPE_DEPENDENCY_INFO};
                dep.memoryBarrierCount=1;
                dep.pMemoryBarriers=&b;
                vkCmdPipelineBarrier2(cmd,&dep);
            }
            if (slot.measured && !child)
                vkCmdWriteTimestamp2(cmd,VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT,slot.buildClock,1);
            check(vkEndCommandBuffer(cmd),"End AS build");
            check(d.submit({"lighting-scene",cmd,&graph},pending),"Submit AS build");
            owner=slot.serial;
            slot.last=pending;
            pool.submitted(pending);
            layout=std::move(next);
        } catch (...) {
            if (!pending && (!shared || root)) pool.cancel();
            slot.measured=false;
            throw;
        }
    }
};

void Advanced::retire(Flight& slot) {
    if (slot.scene) slot.scene->retire(slot.serial);
    if (slot.measured) {
        uint64_t stamp[2]{};
        check(vkGetQueryPoolResults(slot.dev.dev,slot.buildClock,0,2,sizeof(stamp),stamp,sizeof(uint64_t),
              VK_QUERY_RESULT_64_BIT),"Read AS timestamps");
        auto delta=(stamp[1]-stamp[0]) & (~0ull>>(64-slot.dev.timestampBits));
        slot.sceneGpu=float(double(delta)*slot.dev.props.limits.timestampPeriod*1.e-6);
        slot.measured=false;
    }
}

gpu::RayScene::View Advanced::acceleration(Device& dev, Flight& slot, const Stream& store, const MwFrame& f) {
    auto start=Clock::now();
    uint32_t solids=uint32_t(f.view[7][0]);
    bool unchanged=scene && history && world==f.delta.world && objects.size()>=solids &&
        scene->layout.solids==solids && scene->layout.data[0]==store.versions[0] &&
        scene->layout.data[1]==store.versions[1] &&
        !std::memcmp(objects.data(),f.objects.data,solids*sizeof(Record));
    Layout next;
    if (!unchanged) next=Layout(store,f);
    if (!unchanged && (!scene || !scene->layout.stationary(next))) {
        auto reusable=[&](auto& candidate) {
            if (!candidate || candidate->pending || candidate->root->busy() || !candidate->layout.same(next))
                return false;
            return candidate->layout.revisions==next.revisions ||
                   (candidate->pieces.empty() && next.shapes.size()==1);
        };
        auto previous=scene;
        if (!reusable(scene)) scene=reusable(slot.scene) ? slot.scene : nullptr;
        bool fresh=!scene;
        if (fresh) scene=std::make_shared<Hierarchy>(dev);
        slot.scene=scene;
        slot.measured=detail && dev.timestampBits;
        scene->record(dev,slot,store,std::move(next),fresh,previous.get());
    } else if (!unchanged) scene->layout=std::move(next);
    slot.resident=scene->root->storageBytes()+scene->pieces.bytes;
    slot.pages=std::max(1u,scene->pieces.count);
    slot.shared=uint32_t(scene->layout.shapes.size())-slot.builds-slot.updates;
    slot.scratch=scene->root->scratchBytes();
    if (scene->additions) slot.scratch+=scene->additions->root->scratchBytes();
    slot.buildMs=elapsed(start);
    return scene->root->view();
}

void Stream::reserveLighting() {
    // 在标题切入世界时留出首批流式网格的容量，防止层层扩容重建整张图。
    uint64_t memory=deviceCapacity(dev);
    uint32_t reserve=memory>=(8ull<<30) ? 128u : memory>=(4ull<<30) ? 64u : 16u;
    minimum[0]=reserve<<20;
    minimum[1]=reserve<<19;
    localSize[1]=1<<20;
    uint64_t mb=std::clamp<uint64_t>(memory>>23,32,1024);
    if (auto s=std::getenv("MW_NATIVE_AS_MB")) {
        char* end=nullptr;
        auto value=std::strtoul(s,&end,10);
        if (end!=s && !*end && value>=1) mb=std::min<uint64_t>(mb,value);
    }
    rayBudget={mb<<20,mb<<18};
}

gpu::RayScene::View Host::trace(Flight& slot,const MwFrame& f) {
    auto& a=program.advanced;
    if (!a.query) return {};
    try {
        return a.acceleration(dev,slot,stream,f);
    } catch (const std::exception& e) {
        // 只处理上游的明确容量失败。坏索引、错误同步、设备丢失仍由调用方报告。
        std::string_view what=e.what();
        bool capacity=what=="Ray hierarchy exceeds storage or scratch budget" ||
            what=="Shared BLAS over storage budget" || what=="Shared TLAS over budget" ||
            what.ends_with(" returned VkResult "+std::to_string(int(VK_ERROR_OUT_OF_DEVICE_MEMORY)));
        if (!capacity) throw;
        std::fprintf(stderr,"Ray query disabled at %llu MiB (%s)\n",stream.rayBudget.storage>>20,e.what());
    }
    // 新增批次有可能已经入队。换图在获取显示图像前完成，旧图和加速结构退休后才释放。
    auto start=Clock::now();
    check(dev.drain(),"Retire ray batches");
    retireAll(true,&slot);
    slot.measured=false;
    a.allow=false;
    a.scene.reset();
    for (auto& flight:flights) flight.scene.reset();
    program.install(views,stream,f,display.format);
    report.plan_ms+=elapsed(start);
    return {};
}
}
