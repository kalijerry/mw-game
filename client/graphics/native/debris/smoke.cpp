//! 真机试跑。两块分别落地，交换列表顺序，撤掉地面后检查是否重新下落。
#include "debris.h"

#include <cmath>
#include <cstdio>
#include <memory>
#include <utility>

static bool run(MwDebrisScene* scene) {
    constexpr float dt = 1.f / 60.f;
    const MwDebrisBox ground{{0, -0.5f, 0}, {4, 0.5f, 4}};
    MwDebrisBody pieces[] = {
        {11, {-1, 2, 0}, 0.25f, {0, 0, 0, 1}, {}, {}},
        {42, {1, 3, 0}, 0.25f, {0, 0, 0, 1}, {}, {}}
    };
    for (unsigned i = 0; i < 180; ++i) {
        std::swap(pieces[0], pieces[1]);
        if (!mw_debris_step_v1(scene, dt, pieces, 2, &ground, 1)) return false;
        if (i == 8 && !(pieces[0].center[1] < 3.f)) return false;
    }
    for (const auto& b : pieces) {
        if (!(std::abs(b.center[1] - b.half) < 0.05f) ||
            !(std::abs(b.velocity[1]) < 0.1f)) return false;
    }
    if (pieces[0].id != 11 || pieces[0].center[0] >= 0 || pieces[1].id != 42 ||
        pieces[1].center[0] <= 0) return false;

    // 拿走一块和地面，保留的那一块应从睡眠状态继续下落。
    for (unsigned i = 0; i < 30; ++i) {
        if (!mw_debris_step_v1(scene, dt, pieces, 1, nullptr, 0)) return false;
    }
    if (!(pieces[0].center[1] < -1.f)) return false;
    if (!mw_debris_step_v1(scene, dt, nullptr, 0, nullptr, 0)) return false;
    pieces[0].center[1] = 4.f;
    pieces[0].velocity[1] = 0.f;
    if (!mw_debris_step_v1(scene, dt, pieces, 1, &ground, 1) ||
        !(pieces[0].center[1] > 3.9f)) return false;

    // v1 规定失败后释放场景，因此无效输入最后测。
    pieces[1].id = pieces[0].id;
    return mw_debris_step_v1(scene, dt, pieces, 2, &ground, 1) == 0;
}

int main() {
    for (unsigned attempt = 0; attempt < 2; ++attempt) {
        std::unique_ptr<MwDebrisScene, decltype(&mw_debris_destroy_v1)>
            scene(mw_debris_create_v1(2), mw_debris_destroy_v1);
        if (!scene) {
            std::fputs("mw_debris: GPU scene unavailable\n", stderr);
            return 1;
        }
        if (!run(scene.get())) {
            std::fputs("mw_debris: simulation check failed\n", stderr);
            return 2;
        }
    }
    std::puts("mw_debris: OK");
    return 0;
}
