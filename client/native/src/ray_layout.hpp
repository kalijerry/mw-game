#pragma once
#include "host.hpp"
#include <algorithm>
#include <cstring>
#include <unordered_map>

namespace desktop::rays {
using namespace studio::gpu;
struct Shape {
    uint32_t vertex, index, count, length;
    uint64_t topology;
    auto operator<=>(const Shape&) const = default;
    uint64_t key() const { return (uint64_t(vertex)<<32)|index; }
};
struct Layout {
    std::vector<Shape> shapes;
    std::vector<uint32_t> mapping, rows;
    std::vector<VkTransformMatrixKHR> transforms;
    uint64_t indexBuffer{}, world{}, data[2]{};
    uint32_t solids{};
    std::vector<uint64_t> revisions;
    Layout()=default;
    Layout(const Stream& store, const MwFrame& f) {
        world = f.delta.world;
        indexBuffer = store.memory[1]->identity;
        data[0]=store.versions[0];
        data[1]=store.versions[1];
        solids=uint32_t(f.view[7][0]);
        std::unordered_map<uint64_t,uint32_t> lookup;
        lookup.reserve(solids);
        shapes.reserve(solids);
        revisions.reserve(solids);
        transforms.reserve(solids);
        mapping.reserve(solids);
        rows.reserve(solids);
        auto records = items<Record>(f.objects);
        for (uint32_t i=0;i<uint32_t(f.view[7][0]);++i) {
            auto& o=records[i];
            if (!o.length || !validTransform(o.transform)) continue;
            auto v=store.positions.find(o.vertex), t=store.topology.find(o.index);
            ensure(v!=store.positions.end() && t!=store.topology.end() && v->second.count%5==0 &&
                   o.length%3==0 && o.length==t->second.count && t->second.maximum<v->second.count/5 &&
                   uint64_t(o.vertex+v->second.count)*4<=store.memory[0]->bytes &&
                   uint64_t(o.index+o.length)*4<=store.memory[1]->bytes, "Invalid ray geometry range");
            Shape shape{o.vertex,o.index,v->second.count/5,o.length,t->second.version};
            auto [it,added]=lookup.emplace(shape.key(),uint32_t(shapes.size()));
            if (added) {
                shapes.push_back(shape);
                revisions.push_back(v->second.version);
            }
            mapping.push_back(it->second);
            transforms.push_back(o.transform);
            rows.push_back(i);
        }
    }
    std::vector<VkAccelerationStructureInstanceKHR> instances() const {
        std::vector<VkAccelerationStructureInstanceKHR> out(rows.size());
        for (size_t i=0;i<rows.size();++i) {
            auto& instance=out[i];
            instance.transform=transforms[i];
            instance.mask=255;
            instance.instanceCustomIndex=rows[i];
            instance.flags=VK_GEOMETRY_INSTANCE_TRIANGLE_FACING_CULL_DISABLE_BIT_KHR;
        }
        return out;
    }
    bool same(const Layout& rhs) const {
        return world==rhs.world && indexBuffer==rhs.indexBuffer && shapes==rhs.shapes &&
               mapping==rhs.mapping && rows==rhs.rows;
    }
    bool stationary(const Layout& rhs) const {
        return revisions==rhs.revisions && same(rhs) &&
               !std::memcmp(transforms.data(),rhs.transforms.data(),transforms.size()*sizeof(transforms[0]));
    }
};

// 同一批上传的几何共用一份不可变底层分配。保存叶子视图，绝不保存上一代树。
struct Pieces {
    uint64_t bytes{};
    uint32_t count{};
    struct Batch {
        RayScene::View view;
        uint64_t bytes;
        size_t n;
    };
    struct Piece {
        std::shared_ptr<Batch> batch;
        uint32_t mesh;
    };
    std::vector<Piece> parts;
    bool empty() const { return parts.empty(); }
#ifdef MW_SHARED_GEOMETRY
    static std::shared_ptr<Batch> batch(const RayScene& root,size_t n) {
        return std::make_shared<Batch>(Batch{root.view(),root.storageBytes(),n});
    }

    bool reuse(const Layout& old,const Pieces& prior,const RayScene& base,const Layout& next,Layout& missing) {
        std::unordered_map<uint64_t,uint32_t> byRange;
        byRange.reserve(old.shapes.size());
        for (uint32_t i=0;i<old.shapes.size();++i) byRange.emplace(old.shapes[i].key(),i);
        auto initial=prior.empty() ? batch(base,old.shapes.size()) : nullptr;
        std::unordered_map<const Batch*,size_t> references;
        parts.resize(next.shapes.size());
        for (uint32_t i=0;i<next.shapes.size();++i) {
            auto it=byRange.find(next.shapes[i].key());
            if (it==byRange.end() || old.shapes[it->second]!=next.shapes[i] ||
                old.revisions[it->second]!=next.revisions[i]) continue;
            parts[i]=initial ? Piece{initial,it->second} : prior.parts[it->second];
            references[parts[i].batch.get()]++;
        }
        // 清理零散旧批次，单帧最多额外重排 32 个网格。避免长时间跨区累积大量空洞。
        size_t allowance=32;
        for (auto& [page,used] : references) {
            if (used<=allowance && (used*4<page->n || (references.size()>128 && used<8))) {
                allowance-=used;
                used=0;
            }
        }
        for (uint32_t i=0;i<parts.size();++i) {
            auto& part=parts[i];
            if (part.batch && references.at(part.batch.get())) continue;
            part={nullptr,uint32_t(missing.shapes.size())};
            missing.shapes.push_back(next.shapes[i]);
        }
        if (missing.shapes.size()==parts.size()) {
            parts.clear();
            return false;
        }
        // 一个合法实例足以发布该批次全部 BLAS，最终 TLAS 下方绑定全部有效行。
        if (!missing.shapes.empty()) {
            missing.rows.push_back(0);
            missing.mapping.push_back(0);
            missing.transforms.push_back(next.transforms.front());
        }
        return true;
    }

    void append(const RayScene& root,size_t n) {
        auto added=batch(root,n);
        for (auto& piece:parts) if (!piece.batch) piece.batch=added;
    }

    std::unique_ptr<RayScene> join(Device& device,Resources& pool,Graph& graph,const Layout& layout,RayBudget budget) {
        std::vector<RayScene::View> views;
        std::unordered_map<const Batch*,uint32_t> known;
        std::vector<uint32_t> page,mesh;
        for (auto i:layout.mapping) {
            auto& p=parts[i];
            auto [it,first]=known.emplace(p.batch.get(),uint32_t(views.size()));
            if (first) {
                views.push_back(p.batch->view);
                bytes+=p.batch->bytes;
            }
            page.push_back(it->second);
            mesh.push_back(p.mesh);
        }
        count=uint32_t(views.size());
        auto instances=layout.instances();
        return RayScene::compose(graph,device,pool,views,instances,page,mesh,budget);
    }
#endif
};
}
