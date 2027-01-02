#pragma once
#include <cstdint>

// 仅用于本机构建的宿主和已加载模块。单一提交线程，时间与抖动以实际相机为准。
struct LightingFrame {
    float view[16], projection[16];
    float x, y, milliseconds;
    uint32_t reset, enabled;
    uint32_t presented, generated;
    int32_t result;
    uint32_t id;
    uint64_t window;
    float pacingMs, presentMs, submitMs;
};
enum class LightingStage : uint32_t { Prepare, Record, End };
using SetLightingFrame = void (*)(LightingFrame*, LightingStage);
#ifdef MW_RECONSTRUCT_EXPORT
extern thread_local LightingFrame* current;
namespace bridge { void pace(LightingFrame*,LightingStage); }
#endif
