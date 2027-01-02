// 按退休回执对齐 GPU 步骤、实际查询与场景更新，不阻塞读回。
#include "host.hpp"
#include <cstring>

namespace desktop {
uint64_t deviceCapacity(Device& dev) {
    VkPhysicalDeviceMemoryProperties props{};
    vkGetPhysicalDeviceMemoryProperties(dev.gpu,&props);
    uint64_t bytes=0;
    for (uint32_t i=0;i<props.memoryHeapCount;i++)
        if (props.memoryHeaps[i].flags&VK_MEMORY_HEAP_DEVICE_LOCAL_BIT)
            bytes=std::max<uint64_t>(bytes,props.memoryHeaps[i].size);
    return bytes;
}
uint64_t deviceBytes(Device& dev) {
    VmaBudget heaps[VK_MAX_MEMORY_HEAPS]{};
    vmaGetHeapBudgets(dev.allocator, heaps);
    VkPhysicalDeviceMemoryProperties props{};
    vkGetPhysicalDeviceMemoryProperties(dev.gpu, &props);
    uint64_t bytes = 0;
    for (uint32_t i = 0; i < props.memoryHeapCount; ++i)
        if (props.memoryHeaps[i].flags & VK_MEMORY_HEAP_DEVICE_LOCAL_BIT)
            bytes += heaps[i].statistics.allocationBytes;
    return bytes;
}

// 按提交顺序读取，避免环形槽跨过零时较新的回执抢先覆盖较旧的帧。
void Host::retireAll(bool wait, Flight* skip) {
    for (size_t i=0;i<flights.size();i++) {
        auto& flight=flights[(next+i)%flights.size()];
        if (&flight==skip) continue;
        collect(flight,wait);
        if (flight.last) return;
    }
}

void Host::collect(Flight& slot, bool wait) {
    if (!slot.last) return;
    auto status = slot.last.query(dev.dev);
    if (status == VK_NOT_READY && !wait) return;
    if (status == VK_NOT_READY) {
        auto start = Clock::now();
        status = dev.wait(slot.last, 10000000000ull);
        report.wait_ms += elapsed(start);
    }
    check(status, "Retire frame");
    program.advanced.retire(slot);
    if (slot.rendered) {
        auto r = *slot.rendered;
        auto& s = *program.session;
        ensure(s.ready(program.unit, r), "Expired frame receipt");
        if (slot.serial >= report.gpu_serial) {
            report.gpu_ms = float(s.gpuMilliseconds(program.unit, r).value_or(-1.));
            channel.complete(slot, report.gpu_ms, program);
            report.gpu_frame = slot.frame;
            report.gpu_world = slot.world;
            report.gpu_serial = slot.serial;
            const auto count = s.timedStepCount(program.unit);
            std::fill_n(report.steps, 8, 0.f);
            if (program.advanced.active) {
                std::vector<double> samples(count);
                if (count) s.stepMilliseconds(program.unit,r,samples);
                program.advanced.measure(slot,s,program.unit,report,samples);
            } else if (count == 8 || (program.extension && count == 9)) {
                double samples[9]{};
                // 可选调色程序在可见性之后执行，计入对应的分块着色时间。
                if (s.stepMilliseconds(program.unit, r, std::span(samples, count))) {
                    for (uint32_t i = 0; i < count; ++i)
                        report.steps[i - uint32_t(count == 9 && i > 1)] += float(samples[i]);
                }
            }
            if (program.counters) {
                auto data = s.read(program.unit, r, s.plan(program.unit).output("stats"));
                ensure(data && data->size() == 16, "No tile measurements");
                std::memcpy(report.groups, data->data(), 8);
                std::memcpy(report.drawn, data->data() + 8, 8);
            }
        }
    }
    report.completed = std::max(report.completed, slot.serial);
    slot.rendered.reset();
    slot.last = {};
    slot.retired.clear();
    // 载入整套图块的临时空间很大，不让三个帧槽都常驻峰值。
    if (slot.staging.bytes > (16u << 20)) slot.staging = Buffer{};
}


void Advanced::measure(Flight& slot,Session& s,Unit unit,MwReply& report,std::span<const double> times) {
    auto& plan=s.plan(unit);
    uint32_t counters[16]{};
    if (frame[14][0]>0) {
        auto data=s.read(unit,*slot.rendered,plan.output("rays"));
        ensure(data && data->size()==sizeof(counters),"Missing lighting counters");
        std::memcpy(counters,data->data(),sizeof(counters));
    }
    auto file=detail.get();
    if (file) {
        std::fprintf(file,"{\"serial\":%llu,\"frame\":%llu,\"world\":%llu,\"quality\":%u,"
            "\"revision\":%u,\"exposure\":%.5f,\"look\":%s,\"reset\":\"%s\","
            "\"query\":%u,\"hdr\":%u,\"builds\":%u,\"refits\":%u,\"scene_cpu_ms\":%.5f,"
            "\"updates\":%u,\"tlas_builds\":%u,\"pages\":%u,\"reused_blas\":%u,\"scene_gpu_ms\":%.5f,\"as_bytes\":%llu,\"scratch\":%llu,"
            "\"cpu_ms\":%.5f,\"plan_ms\":%.5f,\"history\":%u,\"debug\":%u,\"denoise\":%u,\"taa\":%u,"
            "\"internal\":[%.0f,%.0f],\"output\":[%.0f,%.0f],\"tiles\":[%u,%u],"
            "\"sr\":%u,\"fg\":%u,\"fg_active\":%u,\"presented\":%u,\"generated\":%u,\"fg_result\":%d,"
            "\"present_id\":%u,\"pacing_ms\":%.5f,\"interop_submit_ms\":%.5f,\"present_ms\":%.5f,"
            "\"submitted_us\":%llu,\"wait_ms\":%.5f,\"gpu_ms\":%.5f,\"upload\":%llu,\"device_bytes\":%llu,\"counts\":[",
            slot.serial,slot.frame,slot.world,slot.preset,slot.revision,slot.exposure,slot.overrides.c_str(),slot.resetReason,
            slot.query,hdr,slot.builds,slot.refits,
            slot.buildMs,slot.updates,slot.topBuilds,slot.pages,slot.shared,slot.sceneGpu,slot.resident,slot.scratch,
            slot.cpuMs,slot.planMs,slot.reused,slot.debug,slot.denoise,slot.taa,
            frame[8][2],frame[8][3],frame[49][2],frame[49][3],slot.visible[0],slot.visible[1],
            upscale,generate,generate && slot.reconstruction.enabled,slot.reconstruction.presented,slot.reconstruction.generated,
            slot.reconstruction.result,slot.reconstruction.id,slot.reconstruction.pacingMs,
            slot.reconstruction.submitMs,slot.reconstruction.presentMs,
            slot.timestamp,slot.waitMs,report.gpu_ms,slot.bytes,slot.deviceBytes);
        for (size_t i=0;i<16;i++) std::fprintf(file,"%s%u",i?",":"",counters[i]);
        auto costs=s.costs(unit).executor;
        auto& ext=costs.extensions;
        std::fprintf(file,"],\"pool_peak\":%llu,\"pool_bytes\":%llu,\"extension_imports\":%llu,"
            "\"extension_private\":%llu,\"modules\":%llu,\"pass_instances\":%llu,\"external_submits\":%llu,"
            "\"external_waits\":%llu,\"graph_submits\":%llu,\"steps_ms\":{",
            costs.resources.peakBytes,costs.resources.allocatedBytes,ext.importedBytes,ext.persistentBytes,
            ext.libraries,ext.instances,ext.queueSubmissions,ext.gpuWaits,costs.submissions);
    }
    for (uint32_t i=0;i<times.size();i++) {
        auto name=plan.workName(i);
        if (file) std::fprintf(file,"%s\"%.*s\":%.5f",i?",":"",int(name.size()),name.data(),times[i]);
        if (name!="visibility" && name!="visibleTiles" && name!="sunlight" && name!="mask" &&
            name!="terrain" && name!="transparent" && name!="hand" && name!="interface") continue;
        size_t bucket=name=="visibility"?0:name=="visibleTiles"?1:name=="sunlight"?2:
            name=="mask"?3:name=="terrain"?4:name=="transparent"?5:name=="hand"?6:7;
        report.steps[bucket]+=float(times[i]);
    }
    if (file) {
        std::fprintf(file,"}}\n");
        std::fflush(file);
    }
}
}
