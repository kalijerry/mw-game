// 编入锁定版本的 RayScene.cpp。输入只接受该设备已发布的单层批次，不接受裸地址。
// 顶层租约持有所有底层租约。禁止级联，因此旧 TLAS 和移除批次都能按回执回收。
namespace studio::gpu {
std::unique_ptr<RayScene> RayScene::compose(Graph& graph,Device& device,Resources& pool,
        std::span<const View> pages,std::span<const VkAccelerationStructureInstanceKHR> instances,
        std::span<const uint32_t> pageIds,std::span<const uint32_t> meshIds,RayBudget budget) {
    require(device.raySupport && graph.queue().sameQueue(device.graphQueue()),"Invalid composition device");
    const auto& limits=device.raySupport->limits;
    require(!pages.empty() && pages.size()<=instances.size() && instances.size()<=limits.maxInstanceCount &&
            instances.size()<=UINT32_MAX && pageIds.size()==instances.size() && meshIds.size()==instances.size(),
            "Invalid composition dimensions");
    auto state=std::make_shared<State>(device,pool);
    state->deforming=true;
    state->pages.assign(pages.begin(),pages.end());
    for (const auto& page:pages) {
        auto& s=page.scene;
        require(s && &s->device==&device && s->pages.empty() && !s->publication.recording &&
                s->publication.contents.version && s->publication.contents.queue.sameQueue(graph.queue()),
                "Expected submitted triangle batch");
        require(s->storage.bytes<=budget.storage,"Shared BLAS over storage budget");
        budget.storage-=s->storage.bytes;
    }
    state->instances.assign(instances.begin(),instances.end());
    for (size_t i=0;i<instances.size();i++) {
        auto& instance=state->instances[i];
        require(pageIds[i]<pages.size() && !instance.accelerationStructureReference &&
                !instance.instanceShaderBindingTableRecordOffset && validTransform(instance.transform) &&
                !(instance.flags&~VK_GEOMETRY_INSTANCE_TRIANGLE_FACING_CULL_DISABLE_BIT_KHR),
                "Invalid shared instance");
        const auto& page=*pages[pageIds[i]].scene;
        require(meshIds[i]<page.meshes.size() && !page.meshes[meshIds[i]].mesh.bounds &&
                !page.immutable,"Invalid shared triangle mesh");
        VkAccelerationStructureDeviceAddressInfoKHR info{VK_STRUCTURE_TYPE_ACCELERATION_STRUCTURE_DEVICE_ADDRESS_INFO_KHR};
        info.accelerationStructure=page.meshes[meshIds[i]].handle;
        instance.accelerationStructureReference=device.raySupport->address(device.dev,&info);
        require(instance.accelerationStructureReference!=0,"Missing triangle batch address");
    }
    state->records.triangles=1;
    auto bytes=state->size(state->scene,0);
    auto alignment=limits.minAccelerationStructureScratchOffsetAlignment;
    require(bytes<=budget.storage && state->scratch<=budget.scratch &&
            alignment && state->scratch<=UINT64_MAX-(alignment-1),"Shared TLAS over budget");
    state->storage=device.buffer(bytes,VK_BUFFER_USAGE_ACCELERATION_STRUCTURE_STORAGE_BIT_KHR |
        VK_BUFFER_USAGE_SHADER_DEVICE_ADDRESS_BIT,false,false,BufferSharing::GraphicsCompute);
    state->initialized={0,state->storage.bytes};
    state->publication.contents.generation=state->storage.identity;
    state->create(state->scene);
    state->temporary=pool.buffer(state->scratch+alignment-1,bufferUsage(Use::BuildScratch),
                                   Owner::Transient,"TLAS scratch");
    state->transforms=pool.buffer(instances.size_bytes()+15,bufferUsage(Use::BuildInput) |
                                   VK_BUFFER_USAGE_TRANSFER_DST_BIT,Owner::Slot,"TLAS instances");
    auto result=std::unique_ptr<RayScene>(new RayScene(std::move(state)));
    pool.begin(graph,0);
    try { result->write(graph,{},{},false); }
    catch (...) { pool.cancel(); throw; }
    return result;
}
}
