// Plays a picture with deserial procs skia-safe does not wrap yet: Skia m158 draws no image from a
// picture unless a proc decodes it (`SkReadBuffer.cpp`, `deserialize_image`). Typefaces need none:
// this build registers the FreeType factory (`SK_TYPEFACE_FACTORY_FREETYPE`), which reads the
// font data CanvasKit embeds.
#include "include/core/SkCanvas.h"
#include "include/core/SkColorSpace.h"
#include "include/core/SkData.h"
#include "include/core/SkImage.h"
#include "include/core/SkPicture.h"
#include "include/core/SkSerialProcs.h"

// Draws the picture into `pixels` (premultiplied RGBA, sRGB, cleared to transparent first).
extern "C" bool calib_play(const void* data, size_t size, int width, int height, void* pixels,
                           size_t row_bytes) {
    SkDeserialProcs procs;
    procs.fImageDataProc = [](sk_sp<SkData> encoded, std::optional<SkAlphaType> alphaType,
                              void*) -> sk_sp<SkImage> {
        return SkImages::DeferredFromEncodedData(std::move(encoded), alphaType);
    };
    sk_sp<SkPicture> picture = SkPicture::MakeFromData(data, size, &procs);
    if (!picture) return false;
    SkImageInfo info = SkImageInfo::Make(width, height, kRGBA_8888_SkColorType,
                                         kPremul_SkAlphaType, SkColorSpace::MakeSRGB());
    std::unique_ptr<SkCanvas> canvas = SkCanvas::MakeRasterDirect(info, pixels, row_bytes);
    if (!canvas) return false;
    canvas->clear(SK_ColorTRANSPARENT);
    canvas->drawPicture(picture);
    return true;
}
