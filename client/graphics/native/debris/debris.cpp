//! 将当前局部体素和装饰碎块接到独立的 GPU 场景，结果只用于绘制。
#include "debris.h"

#include <PxPhysicsAPI.h>
#include <PxVulkanContext.h>
#include <extensions/PxSimpleFactory.h>

#include <array>
#include <atomic>
#include <cmath>
#include <cstdio>
#include <map>
#include <memory>
#include <unordered_map>

#if !defined(PX_SUPPORT_VULKAN_PHYSX) || !defined(DISABLE_CUDA_PHYSX)
#error "This adapter requires the independent compute build of the SDK."
#endif

using namespace physx;

namespace {
// 基础库在进程中只能存在一份。第二个调用者沿用普通碎块。
std::atomic_flag in_use = ATOMIC_FLAG_INIT;

struct Errors final : PxErrorCallback {
    std::atomic<bool> failed{false};

    void reportError(PxErrorCode::Enum code, const char* message, const char*, int) override {
        if (code == PxErrorCode::eNO_ERROR || code == PxErrorCode::eDEBUG_INFO ||
            code == PxErrorCode::ePERF_WARNING) return;
        std::fprintf(stderr, "mw_debris [%d] %s\n", int(code), message ? message : "");
        if (code != PxErrorCode::eDEBUG_WARNING) failed = true;
    }
};

struct Extensions {
    bool active = false;
    ~Extensions() { if (active) PxCloseExtensions(); }
};

struct Release {
    template<class T> void operator()(T* object) const { object->release(); }
};
template<class T> using Owned = std::unique_ptr<T, Release>;

PxVec3 vec(const float* a) { return PxVec3(a[0], a[1], a[2]); }
void write(float* a, PxVec3 v) {
    a[0] = v.x;
    a[1] = v.y;
    a[2] = v.z;
}

PxQuat quat(const float* q) { return PxQuat(q[0], q[1], q[2], q[3]); }

bool valid(const MwDebrisBody& b) {
    return b.id != 0 && b.half >= 0.001f && b.half <= 16.f &&
           vec(b.center).isFinite() && quat(b.rotation).isSane() &&
           vec(b.velocity).isFinite() && vec(b.spin).isFinite();
}

template<class T> struct Actor {
    Owned<T> rigid;
    bool seen = false;
};

struct Chip : Actor<PxRigidDynamic> {
    float half = 0;
};

template<class Map> void remove_stale(Map& actors, PxScene& world) {
    for (auto it = actors.begin(); it != actors.end();) {
        if (it->second.seen) {
            it->second.seen = false;
            ++it;
        } else {
            // 仅唤醒上一帧接触该物体的刚体。
            world.removeActor(*it->second.rigid, true);
            it = actors.erase(it);
        }
    }
}
} // namespace

struct MwDebrisScene {
    // 逆序析构，刚体先于场景，场景先于设备，回调最后销毁。
    Errors errors;
    PxDefaultAllocator allocator;
    Owned<PxFoundation> foundation;
    Owned<PxPhysics> physics;
    Extensions extensions;
    Owned<PxVulkanContext> gpu;
    Owned<PxDefaultCpuDispatcher> dispatcher;
    Owned<PxScene> world;
    Owned<PxMaterial> material;
    std::map<std::array<float, 6>, Actor<PxRigidStatic>> terrain;
    std::unordered_map<uint32_t, Chip> chips;
    uint32_t capacity = 0;

    bool open(uint32_t limit) {
        capacity = limit;
        chips.reserve(limit);
        foundation.reset(PxCreateFoundation(PX_PHYSICS_VERSION, allocator, errors));
        if (!foundation) return false;
        physics.reset(PxCreatePhysics(PX_PHYSICS_VERSION, *foundation, PxTolerancesScale()));
        if (!physics) return false;
        extensions.active = PxInitExtensions(*physics, nullptr);
        if (!extensions.active) return false;
        gpu.reset(PxCreateVulkanContext(*foundation));
        if (!gpu) return false;
        dispatcher.reset(PxDefaultCpuDispatcherCreate(1));
        if (!dispatcher) return false;
        PxSceneDesc desc(physics->getTolerancesScale());
        desc.cpuDispatcher = dispatcher.get();
        desc.filterShader = PxDefaultSimulationFilterShader;
        desc.flags |= PxSceneFlag::eENABLE_GPU_DYNAMICS;
        desc.broadPhaseType = PxBroadPhaseType::eGPU;
        desc.gravity = PxVec3(0.f, -22.f, 0.f);
        world.reset(PxCreateVulkanScene(*physics, desc, *gpu));
        if (!world || !world->getFlags().isSet(PxSceneFlag::eENABLE_GPU_DYNAMICS) ||
            world->getBroadPhaseType() != PxBroadPhaseType::eGPU) return false;
        material.reset(physics->createMaterial(0.65f, 0.55f, 0.3f));
        if (!material || errors.failed) return false;
        std::fprintf(stderr, "mw_debris GPU: %s\n", gpu->getDeviceName());
        return true;
    }

    bool sync_terrain(const MwDebrisBox* boxes, uint32_t count) {
        for (uint32_t i = 0; i < count; ++i) {
            const PxVec3 p = vec(boxes[i].center), h = vec(boxes[i].half);
            if (!p.isFinite() || !h.isFinite() || h.minElement() <= 0.f) return false;
            auto& box = terrain[{p.x, p.y, p.z, h.x, h.y, h.z}];
            box.seen = true;
            if (box.rigid) continue;
            box.rigid.reset(PxCreateStatic(*physics, PxTransform(p), PxBoxGeometry(h), *material));
            if (!box.rigid || !world->addActor(*box.rigid)) return false;
        }
        remove_stale(terrain, *world);
        return !errors.failed;
    }

    bool sync_chips(const MwDebrisBody* bodies, uint32_t count) {
        for (uint32_t i = 0; i < count; ++i) {
            const auto& b = bodies[i];
            if (!valid(b)) return false;
            auto& item = chips[b.id];
            if (item.seen) return false;
            item.seen = true;
            if (item.rigid) {
                if (item.half != b.half) return false;
                continue;
            }
            item.half = b.half;
            PxTransform pose(vec(b.center), quat(b.rotation).getNormalized());
            item.rigid.reset(PxCreateDynamic(*physics, pose, PxBoxGeometry(PxVec3(b.half)),
                                             *material, 1.f));
            if (!item.rigid) return false;
            item.rigid->setLinearDamping(0.25f);
            item.rigid->setMaxAngularVelocity(32.f);
            item.rigid->setRigidBodyFlag(PxRigidBodyFlag::eENABLE_SPECULATIVE_CCD, true);
            item.rigid->setLinearVelocity(vec(b.velocity));
            item.rigid->setAngularVelocity(vec(b.spin));
            if (!world->addActor(*item.rigid)) return false;
        }
        remove_stale(chips, *world);
        return !errors.failed;
    }

    bool step(float dt, MwDebrisBody* bodies, uint32_t n, const MwDebrisBox* boxes, uint32_t m) {
        if (errors.failed || !(dt > 0.f && dt <= 0.05f) || n > capacity || m > 32768 ||
            (n && !bodies) || (m && !boxes)) return false;
        if (!sync_terrain(boxes, m) || !sync_chips(bodies, n)) return false;
        if (!n) return true;
        const auto parts = static_cast<unsigned>(std::ceil(120.f * dt));
        for (unsigned k = 0; k < parts; ++k) {
            PxU32 status = 0;
            if (!world->simulate(dt / parts) || !world->fetchResults(true, &status) ||
                status != 0 || errors.failed) return false;
        }
        for (uint32_t i = 0; i < n; ++i) {
            auto& b = bodies[i];
            const auto& actor = *chips.at(b.id).rigid;
            const PxTransform pose = actor.getGlobalPose();
            write(b.center, pose.p);
            write(b.velocity, actor.getLinearVelocity());
            write(b.spin, actor.getAngularVelocity());
            b.rotation[0] = pose.q.x;
            b.rotation[1] = pose.q.y;
            b.rotation[2] = pose.q.z;
            b.rotation[3] = pose.q.w;
            if (!valid(b)) return false;
        }
        return !errors.failed;
    }
};

MwDebrisScene* mw_debris_create_v1(uint32_t capacity) {
    if (!capacity || capacity > 10000 || in_use.test_and_set()) return nullptr;
    try {
        auto scene = std::make_unique<MwDebrisScene>();
        if (scene->open(capacity)) return scene.release();
    } catch (...) {}
    in_use.clear();
    return nullptr;
}

uint32_t mw_debris_step_v1(MwDebrisScene* scene, float seconds, MwDebrisBody* bodies,
                           uint32_t count, const MwDebrisBox* boxes, uint32_t box_count) {
    if (!scene) return 0;
    try {
        if (scene->step(seconds, bodies, count, boxes, box_count)) return 1;
    } catch (...) {}
    scene->errors.failed = true;
    return 0;
}

void mw_debris_destroy_v1(MwDebrisScene* scene) {
    if (scene) {
        delete scene;
        in_use.clear();
    }
}
