// Reads a glyph's outline through the HarfBuzz bundled with the Skia build: `glyphCommands`
// (`core/src/text/font/harfbuzz.ts`) draws each outline with HarfBuzz and scales its font units
// itself, so the ink of a decoration reads the same font units here.
#include "hb.h"

namespace {

/// Where the draw callbacks collect commands: `[kind, count, coords...]`, `kind` 0 close, 1 move,
/// 2 line, 3 quadratic, 4 cubic.
struct DrawData {
  double* out;
  size_t length;
  size_t capacity;
  bool overflow;
};

void put(DrawData* data, double value) {
  if (data->length >= data->capacity) {
    data->overflow = true;
    return;
  }
  data->out[data->length++] = value;
}

void emit(DrawData* data, double kind, double count) {
  put(data, kind);
  put(data, count);
}

void move_to(hb_draw_funcs_t*, void* draw_data, hb_draw_state_t*, float x, float y, void*) {
  auto* data = static_cast<DrawData*>(draw_data);
  emit(data, 1, 2);
  put(data, x);
  put(data, y);
}

void line_to(hb_draw_funcs_t*, void* draw_data, hb_draw_state_t*, float x, float y, void*) {
  auto* data = static_cast<DrawData*>(draw_data);
  emit(data, 2, 2);
  put(data, x);
  put(data, y);
}

void quadratic_to(hb_draw_funcs_t*, void* draw_data, hb_draw_state_t*, float x1, float y1,
                  float x, float y, void*) {
  auto* data = static_cast<DrawData*>(draw_data);
  emit(data, 3, 4);
  put(data, x1);
  put(data, y1);
  put(data, x);
  put(data, y);
}

void cubic_to(hb_draw_funcs_t*, void* draw_data, hb_draw_state_t*, float x1, float y1, float x2,
              float y2, float x, float y, void*) {
  auto* data = static_cast<DrawData*>(draw_data);
  emit(data, 4, 6);
  put(data, x1);
  put(data, y1);
  put(data, x2);
  put(data, y2);
  put(data, x);
  put(data, y);
}

void close_path(hb_draw_funcs_t*, void* draw_data, hb_draw_state_t*, void*) {
  auto* data = static_cast<DrawData*>(draw_data);
  emit(data, 0, 0);
}

}  // namespace

/// Draws `glyph` of the font in `data` at the design axes `axis_tags`/`axis_values` into `out`,
/// as `[kind, count, coords...]` doubles. Returns the doubles written, or -1 when `capacity`
/// cannot hold them.
extern "C" long pd_hb_outline(const void* font_data, size_t font_size, const unsigned* axis_tags,
                              const float* axis_values, size_t axis_count, unsigned glyph,
                              double* out, size_t capacity) {
  hb_blob_t* blob = hb_blob_create(static_cast<const char*>(font_data), font_size,
                                   HB_MEMORY_MODE_READONLY, nullptr, nullptr);
  hb_face_t* face = hb_face_create(blob, 0);
  hb_font_t* font = hb_font_create(face);
  unsigned upem = hb_face_get_upem(face);
  hb_font_set_scale(font, upem, upem);
  if (axis_count > 0) {
    hb_variation_t* variations =
        static_cast<hb_variation_t*>(hb_malloc(sizeof(hb_variation_t) * axis_count));
    for (size_t index = 0; index < axis_count; index++) {
      variations[index].tag = static_cast<hb_tag_t>(axis_tags[index]);
      variations[index].value = static_cast<float>(axis_values[index]);
    }
    hb_font_set_variations(font, variations, axis_count);
    hb_free(variations);
  }
  hb_draw_funcs_t* funcs = hb_draw_funcs_create();
  hb_draw_funcs_set_move_to_func(funcs, move_to, nullptr, nullptr);
  hb_draw_funcs_set_line_to_func(funcs, line_to, nullptr, nullptr);
  hb_draw_funcs_set_quadratic_to_func(funcs, quadratic_to, nullptr, nullptr);
  hb_draw_funcs_set_cubic_to_func(funcs, cubic_to, nullptr, nullptr);
  hb_draw_funcs_set_close_path_func(funcs, close_path, nullptr, nullptr);
  DrawData collected{out, 0, capacity, false};
  hb_font_draw_glyph(font, glyph, funcs, &collected);
  hb_draw_funcs_destroy(funcs);
  hb_font_destroy(font);
  hb_face_destroy(face);
  hb_blob_destroy(blob);
  return collected.overflow ? -1L : static_cast<long>(collected.length);
}
