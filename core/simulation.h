#pragma once
#include <stdint.h>

// Mirrors the repr(C) types in src/lib.rs. All values cross by copy.
typedef struct {
    int32_t hz, brightness, profile, interval_ms;
} SimSettings;

typedef struct {
    int32_t cpu_c, igpu_c, dgpu_c;  // Tctl, Radeon 680M edge, RX 7700S edge
    int32_t cpu_load, dgpu_load;   // percent
    int32_t cpu_rpm, gpu_rpm;
    int32_t package_w, dgpu_w;     // whole APU package, separate RX draw
} SimSample;

#ifdef __cplusplus
extern "C" {
#endif

// Invalid rates default to 2 Hz, brightness saturates at 0/3, unknown profiles select 0.
SimSettings sim_settings(int32_t hz, int32_t brightness, int32_t profile);

// Supply monotonic milliseconds from one shared timer. No I/O or internal clock.
SimSample sim_sample(uint64_t elapsed_ms);

#ifdef __cplusplus
}
#endif
