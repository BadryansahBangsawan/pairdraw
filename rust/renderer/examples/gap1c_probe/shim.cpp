// Plays a picture with the calibration player's deserial procs, optionally replacing the 160 px
// emoji images it embeds with the m158 replay of their own paragraph pictures. The image proc
// decodes each embedded image, matches its premultiplied pixels against the recorded CanvasKit
// snapshot, and returns the replacement image when one clearly matches.
#include "include/core/SkCanvas.h"
#include "include/core/SkColorSpace.h"
#include "include/core/SkData.h"
#include "include/core/SkImage.h"
#include "include/core/SkImageInfo.h"
#include "include/core/SkPicture.h"
#include "include/core/SkSerialProcs.h"
#include "include/core/SkSurface.h"

#include <climits>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <memory>
#include <optional>
#include <utility>
#include <vector>

namespace {

struct Replacement {
    sk_sp<SkImage> image;
    std::vector<uint8_t> reference;
};

std::vector<Replacement> g_replacements;

bool read_premul_160(const sk_sp<SkImage>& image, std::vector<uint8_t>* out) {
    if (!image || image->width() != 160 || image->height() != 160) return false;
    out->resize(160 * 160 * 4);
    SkImageInfo info = SkImageInfo::Make(160, 160, kRGBA_8888_SkColorType, kPremul_SkAlphaType,
                                         SkColorSpace::MakeSRGB());
    return image->readPixels(info, out->data(), 160 * 4, 0, 0);
}

sk_sp<SkImage> decode_image(sk_sp<SkData> encoded, std::optional<SkAlphaType> alpha_type) {
    return SkImages::DeferredFromEncodedData(std::move(encoded), alpha_type);
}

SkDeserialProcs image_procs() {
    SkDeserialProcs procs;
    procs.fImageDataProc = [](sk_sp<SkData> encoded, std::optional<SkAlphaType> alpha_type,
                              void*) -> sk_sp<SkImage> {
        return decode_image(std::move(encoded), alpha_type);
    };
    return procs;
}

struct PlayContext {
    int substituted;
    int ambiguous;
    int worst;
};

}  // namespace

extern "C" void gap1c_clear_replacements() {
    g_replacements.clear();
}

extern "C" bool gap1c_add_replacement(const void* unpremul, size_t unpremul_len,
                                      const void* reference, size_t reference_len) {
    if (unpremul_len != 160 * 160 * 4 || reference_len != 160 * 160 * 4) return false;
    SkImageInfo info = SkImageInfo::Make(160, 160, kRGBA_8888_SkColorType, kUnpremul_SkAlphaType,
                                         SkColorSpace::MakeSRGB());
    sk_sp<SkData> data = SkData::MakeWithCopy(unpremul, unpremul_len);
    sk_sp<SkImage> image = SkImages::RasterFromData(info, std::move(data), 160 * 4);
    if (!image) return false;
    Replacement replacement;
    replacement.image = std::move(image);
    const auto* bytes = static_cast<const uint8_t*>(reference);
    replacement.reference.assign(bytes, bytes + reference_len);
    g_replacements.push_back(std::move(replacement));
    return true;
}

extern "C" bool gap1c_play_plain(const void* data, size_t size, int width, int height,
                                 void* pixels, size_t row_bytes) {
    SkDeserialProcs procs = image_procs();
    sk_sp<SkPicture> picture = SkPicture::MakeFromData(data, size, &procs);
    if (!picture) return false;
    SkImageInfo info = SkImageInfo::Make(width, height, kRGBA_8888_SkColorType, kPremul_SkAlphaType,
                                         SkColorSpace::MakeSRGB());
    std::unique_ptr<SkCanvas> canvas = SkCanvas::MakeRasterDirect(info, pixels, row_bytes);
    if (!canvas) return false;
    canvas->clear(SK_ColorTRANSPARENT);
    canvas->drawPicture(picture);
    return true;
}

extern "C" bool gap1c_play_unpremul(const void* data, size_t size, int width, int height,
                                    void* pixels, size_t row_bytes) {
    SkDeserialProcs procs = image_procs();
    sk_sp<SkPicture> picture = SkPicture::MakeFromData(data, size, &procs);
    if (!picture) return false;
    // CanvasKit's `MakeSurface(160, 160)` surface: RGBA8888, unpremultiplied, sRGB.
    SkImageInfo info = SkImageInfo::Make(width, height, kRGBA_8888_SkColorType,
                                         kUnpremul_SkAlphaType, SkColorSpace::MakeSRGB());
    std::unique_ptr<SkCanvas> canvas = SkCanvas::MakeRasterDirect(info, pixels, row_bytes);
    if (!canvas) return false;
    canvas->clear(SK_ColorTRANSPARENT);
    canvas->drawPicture(picture);
    return true;
}

extern "C" bool gap1c_play_replaced(const void* data, size_t size, int width, int height,
                                    void* pixels, size_t row_bytes, int* substituted,
                                    int* ambiguous, int* worst) {
    PlayContext ctx{0, 0, 0};
    SkDeserialProcs procs;
    procs.fImageCtx = &ctx;
    procs.fImageDataProc = [](sk_sp<SkData> encoded, std::optional<SkAlphaType> alpha_type,
                              void* raw) -> sk_sp<SkImage> {
        auto* ctx = static_cast<PlayContext*>(raw);
        sk_sp<SkImage> decoded = decode_image(std::move(encoded), alpha_type);
        if (!decoded || decoded->width() != 160 || decoded->height() != 160) return decoded;
        std::vector<uint8_t> decoded_pixels;
        if (!read_premul_160(decoded, &decoded_pixels)) return decoded;
        size_t best = SIZE_MAX;
        long long best_sum = LLONG_MAX;
        long long second_sum = LLONG_MAX;
        int best_max = 0;
        for (size_t i = 0; i < g_replacements.size(); ++i) {
            const auto& reference = g_replacements[i].reference;
            long long sum = 0;
            int max = 0;
            for (size_t k = 0; k < decoded_pixels.size(); ++k) {
                int difference = std::abs(int(decoded_pixels[k]) - int(reference[k]));
                sum += difference;
                if (difference > max) max = difference;
            }
            if (sum < best_sum) {
                second_sum = best_sum;
                best_sum = sum;
                best = i;
                best_max = max;
            } else if (sum < second_sum) {
                second_sum = sum;
            }
        }
        if (best != SIZE_MAX && best_max <= 4 && best_sum * 4 < second_sum) {
            ctx->substituted += 1;
            if (best_max > ctx->worst) ctx->worst = best_max;
            return g_replacements[best].image;
        }
        ctx->ambiguous += 1;
        return decoded;
    };
    sk_sp<SkPicture> picture = SkPicture::MakeFromData(data, size, &procs);
    if (!picture) return false;
    SkImageInfo info = SkImageInfo::Make(width, height, kRGBA_8888_SkColorType, kPremul_SkAlphaType,
                                         SkColorSpace::MakeSRGB());
    std::unique_ptr<SkCanvas> canvas = SkCanvas::MakeRasterDirect(info, pixels, row_bytes);
    if (!canvas) return false;
    canvas->clear(SK_ColorTRANSPARENT);
    canvas->drawPicture(picture);
    *substituted = ctx.substituted;
    *ambiguous = ctx.ambiguous;
    *worst = ctx.worst;
    return true;
}
