/* Minimal C shim around vendored libwebp 1.6.0 (ADR-046).
 * Compiled with -include vendor/libwebp-1.6.0/symbol_prefix.h so every libwebp
 * symbol is isolated under pd_webp160_* and cannot clash with Skia's libwebp.
 */

#include <stddef.h>
#include <stdint.h>
#include "webp/encode.h"

int pd_webp160_encoder_version(void) {
    return WebPGetEncoderVersion();
}

int pd_webp160_encode_rgba(const uint8_t* rgba,
                           int width,
                           int height,
                           int stride,
                           float quality,
                           int lossless,
                           int method,
                           uint8_t** out_data,
                           size_t* out_size) {
    if (!rgba || !out_data || !out_size || width <= 0 || height <= 0 || stride < width * 4) {
        return 0;
    }

    WebPConfig config;
    if (!WebPConfigPreset(&config, WEBP_PRESET_DEFAULT, quality)) {
        return 0;
    }
    config.lossless = lossless ? 1 : 0;
    config.method = method;

    WebPPicture pic;
    if (!WebPPictureInit(&pic)) {
        return 0;
    }
    pic.width = width;
    pic.height = height;
    pic.use_argb = lossless ? 1 : 0;

    if (!WebPPictureImportRGBA(&pic, rgba, stride)) {
        WebPPictureFree(&pic);
        return 0;
    }

    WebPMemoryWriter writer;
    WebPMemoryWriterInit(&writer);
    pic.writer = WebPMemoryWrite;
    pic.custom_ptr = &writer;

    const int ok = WebPEncode(&config, &pic);
    WebPPictureFree(&pic);
    if (!ok) {
        WebPMemoryWriterClear(&writer);
        return 0;
    }

    *out_data = writer.mem;
    *out_size = writer.size;
    return 1;
}

void pd_webp160_free(uint8_t* ptr) {
    WebPFree(ptr);
}
