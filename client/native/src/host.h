// 桌面渲染桥版本 1。Windows x64，小端，单一提交线程。只有调用期间借用输入。
// 所有长度和偏移均按字节计算。调用方持有窗口，宿主持有设备和上传副本。
#pragma once
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

enum MwOperation { MW_OPEN=1, MW_SUBMIT, MW_POLL, MW_RESIZE, MW_PIXELS, MW_CLOSE, MW_UPLOAD,
                   MW_OPEN_CLIENT, MW_PACK, MW_TUNE };
enum MwFlags { MW_VSYNC=1, MW_VALIDATE=2, MW_DUAL=4, MW_COUNTERS=8, MW_EXTENSION=16 };
enum MwPool { MW_VERTICES, MW_INDICES, MW_TILES, MW_ATLAS, MW_COVERAGE };
typedef struct MwSpan { const void* data; uint64_t bytes; } MwSpan;

typedef struct MwConfig {
    uint64_t hwnd;
    uint32_t width, height, flags, reserved;
    // 为空表示全可见。非空时每眼按行排列，每像素一个字节，0 表示隐藏。
    MwSpan visibility;
} MwConfig;

typedef struct MwClient { MwConfig config; MwSpan profile; } MwClient;
typedef struct MwRequest { MwSpan input; char* output; uint64_t capacity; } MwRequest;
typedef struct MwPatch {
    uint32_t pool, offset;
    MwSpan source;
} MwPatch;

typedef struct MwDelta {
    uint64_t world, sequence;
    MwSpan patches;
} MwDelta;

typedef struct MwFrame {
    MwDelta delta;
    uint64_t frame, sim_ms, capture;
    // 24 个 float4，末 8 行存两眼的相对变换和非对称视锥。
    float view[24][4];
    MwSpan objects, hand, ui, lamps;
} MwFrame;

typedef struct MwPixels {
    uint64_t capture;
    void* dst;
    uint64_t capacity;
} MwPixels;

typedef struct MwReply {
    void* host;
    uint64_t submitted, completed, frame, world, sequence, upload, gpu_bytes, capture;
    uint32_t width, height, vendor, device, driver, mode, flags, failures;
    uint32_t tiles[2], groups[2];
    float gpu_ms, submit_ms, wait_ms, upload_ms;
    char message[512];
    uint64_t gpu_frame, gpu_world, gpu_serial;
    float steps[8];
    uint32_t drawn[2];
    // submit_ms 是本次调用的总时间，以下各项均已经包含在内。
    float acquire_ms, present_ms, graph_ms, plan_ms;
    uint32_t rendered, storage_limit;
} MwReply;

// 0 成功，负值时 message 包含诊断。回执序号按本设备递增。截图以 capture 标记领取。
typedef int32_t (*MwCall)(uint32_t abi, uint32_t op, void* host, const void* input,
                          uint32_t size, MwReply* result, uint32_t result_size);
#ifdef __cplusplus
}
static_assert(sizeof(MwConfig)==40 && sizeof(MwDelta)==32 && sizeof(MwFrame)==504);
static_assert(sizeof(MwReply)==736);
#endif
