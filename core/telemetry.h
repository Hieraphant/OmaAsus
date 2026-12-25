#pragma once

#include <cstddef>
#include <cstdint>

// One owner on the Qt thread. All slices are borrowed for the duration
// of the callback only. No acquisition thread ever calls into Qt.
extern "C" {
struct ModeStep { int32_t target; bool restart; };
int32_t gpu_pair_bits(int32_t mode);
int32_t gpu_pair_mode(int32_t bits);
ModeStep gpu_preview_step(int32_t current, int32_t target);
struct FeedHandle;
struct TextView {
    const char *data;
    size_t size;
};
// Private, in-process ABI. Only a simulation FeedHandle can execute.
// Inputs are borrowed NUL-terminated UTF-8 strings. Output views expire
// on return from the callback.
struct SettingView { const char *key, *value; };
enum class Operation : int32_t { Apply, Profile, Retry, PowerMode, Panel, GpuMode, Restart };
struct OperationView {
    Operation kind;
    int32_t from, to;
    const SettingView *items;
    size_t count;
    const char *scenario;
};
struct ExecutionVisitor {
    void *context;
    void (*result)(void *, TextView, int32_t, TextView, bool);
    void (*setting)(void *, TextView, double, TextView);
};
bool simulate_batch(FeedHandle *, const OperationView *, const ExecutionVisitor *, bool *pending);
struct FieldView {
    TextView key, label, unit, source, text, error;
    double number, peak; // NaN when absent
    int64_t ageMs, lastGoodMs; // -1 if never observed
    bool stale, sleeping;
};
struct PointView {
    int64_t ms; // monotonic offset from feed startup
    double value; // NaN means a gap
};
struct Visitor {
    void *context;
    void (*field)(void *, const FieldView *);
    void (*section)(void *, int, bool, TextView, const TextView *, size_t);
    void (*trace)(void *, TextView, const PointView *, size_t);
};
struct SnapshotInfo {
    uint64_t revision, nativeSample;
    int64_t nowMs, apuAgeMs, nativeAgeUs;
    bool apuStale, routesChanged;
};

FeedHandle *feed_open_mock();
bool feed_is_mock(const FeedHandle *);
FeedHandle *feed_open(bool live, const char *fixture);
void feed_close(FeedHandle *);
void feed_demand(FeedHandle *, int main, int quick, int hz);
void feed_refresh(const FeedHandle *, int page);
bool feed_visit(FeedHandle *, const Visitor *, SnapshotInfo *);
}
