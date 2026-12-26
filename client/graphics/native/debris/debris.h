//! 装饰碎块 v1 接口。调用线程独占场景，数组在调用返回后立即归还。
#pragma once

#include <stdint.h>

#if defined(_WIN32) && defined(MW_DEBRIS_BUILD)
#define MW_DEBRIS_API __declspec(dllexport)
#elif defined(_WIN32)
#define MW_DEBRIS_API __declspec(dllimport)
#else
#define MW_DEBRIS_API __attribute__((visibility("default")))
#endif

#ifdef __cplusplus
extern "C" {
#endif

typedef struct MwDebrisBody {
    uint32_t id;
    float center[3];
    float half;
    float rotation[4]; // x, y, z, w
    float velocity[3];
    float spin[3];
} MwDebrisBody;

typedef struct MwDebrisBox {
    float center[3];
    float half[3];
} MwDebrisBox;

typedef struct MwDebrisScene MwDebrisScene;

// 同一进程只允许一个活动场景。失败返回空指针。
MW_DEBRIS_API MwDebrisScene* mw_debris_create_v1(uint32_t capacity);

// 输入完整的当前列表。只用新编号的初始位姿。失败返回 0，丢弃本批输出并销毁场景。
MW_DEBRIS_API uint32_t mw_debris_step_v1(MwDebrisScene* scene, float seconds,
    MwDebrisBody* bodies, uint32_t count, const MwDebrisBox* boxes, uint32_t box_count);

MW_DEBRIS_API void mw_debris_destroy_v1(MwDebrisScene* scene);

#ifdef __cplusplus
}
static_assert(sizeof(MwDebrisBody) == 60 && sizeof(MwDebrisBox) == 24);
#endif
