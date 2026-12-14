// HarfBuzz 15.0.0 subsetter (matching harfbuzzjs 1.6.4's `harfbuzz-subset.wasm`) compiled in an
// isolated namespace (`pd_hb1500`) with `HB_EXTERN static` so zero symbols collide with Skia
// m158's bundled HarfBuzz 14.5.1.

#include <algorithm>
#include <atomic>
#include <cassert>
#include <cctype>
#include <cerrno>
#include <cfloat>
#include <climits>
#include <cmath>
#include <cstdarg>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <ctime>
#include <functional>
#include <initializer_list>
#include <limits>
#include <locale.h>
#include <memory>
#include <new>
#include <string>
#include <type_traits>
#include <utility>
#ifdef __APPLE__
#include <xlocale.h>
#endif
#if defined(__unix__) || defined(__APPLE__)
#include <fcntl.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>
#endif
#ifdef _WIN32
#include <windows.h>
#endif

#define HB_NO_MT 1
#define HB_TINY 1
#define HB_USE_INTERNAL_QSORT 1
#define HB_CONFIG_OVERRIDE_H "config-override-subset.h"
#define HB_NO_PRAGMA_GCC_DIAGNOSTIC_ERROR 1
#define HB_EXTERN static

#include "harfbuzz-subset.cc"

#if defined(_WIN32)
#define PD_HB1500_EXPORT
#else
#define PD_HB1500_EXPORT __attribute__((visibility("default")))
#endif

extern "C" {

PD_HB1500_EXPORT int pd_hb1500_static_font_instance(
    const uint8_t* data,
    size_t len,
    const uint32_t* axis_tags,
    const float* axis_values,
    size_t axis_count,
    uint8_t** out_data,
    size_t* out_len
);

PD_HB1500_EXPORT void pd_hb1500_free(uint8_t* ptr);

int pd_hb1500_static_font_instance(
    const uint8_t* data,
    size_t len,
    const uint32_t* axis_tags,
    const float* axis_values,
    size_t axis_count,
    uint8_t** out_data,
    size_t* out_len
) {
    if (!data || len == 0 || !out_data || !out_len) {
        return 0;
    }
    *out_data = nullptr;
    *out_len = 0;

    hb_blob_t* blob = hb_blob_create(
        reinterpret_cast<const char*>(data),
        static_cast<unsigned int>(len),
        HB_MEMORY_MODE_READONLY,
        nullptr,
        nullptr
    );
    hb_face_t* face = hb_face_create(blob, 0);
    hb_blob_destroy(blob);

    hb_subset_input_t* input = hb_subset_input_create_or_fail();
    if (!input) {
        hb_face_destroy(face);
        return 0;
    }
    hb_subset_input_keep_everything(input);
    hb_subset_input_pin_all_axes_to_default(input, face);
    for (size_t i = 0; i < axis_count; ++i) {
        hb_subset_input_pin_axis_location(input, face, axis_tags[i], axis_values[i]);
    }
    hb_face_t* instance = hb_subset_or_fail(face, input);
    hb_subset_input_destroy(input);
    hb_face_destroy(face);
    if (!instance) {
        return 0;
    }

    hb_blob_t* output = hb_face_reference_blob(instance);
    unsigned int size = 0;
    const char* bytes = hb_blob_get_data(output, &size);
    if (size == 0 || !bytes) {
        hb_blob_destroy(output);
        hb_face_destroy(instance);
        return 0;
    }
    uint8_t* copy = static_cast<uint8_t*>(std::malloc(size));
    if (!copy) {
        hb_blob_destroy(output);
        hb_face_destroy(instance);
        return 0;
    }
    std::memcpy(copy, bytes, size);
    hb_blob_destroy(output);
    hb_face_destroy(instance);
    *out_data = copy;
    *out_len = size;
    return 1;
}

void pd_hb1500_free(uint8_t* ptr) {
    std::free(ptr);
}

}
