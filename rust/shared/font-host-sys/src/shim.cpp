// Reads a glyph's outline through the HarfBuzz bundled with the Skia build: `glyphCommands`
// (`core/src/text/font/harfbuzz.ts`) draws each outline with HarfBuzz and scales its font units
// itself, so the ink of a decoration reads the same font units here.
#include <cstddef>
#include <cstdint>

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
/// as `[kind, count, coords...]` doubles. Returns the doubles written, -1 when `capacity`
/// cannot hold them, or -2 when an allocation fails.
extern "C" int64_t pd_hb_outline(const void* font_data, size_t font_size,
                                 const unsigned* axis_tags, const float* axis_values,
                                 size_t axis_count, unsigned glyph, double* out, size_t capacity) {
  hb_blob_t* blob = hb_blob_create(static_cast<const char*>(font_data), font_size,
                                   HB_MEMORY_MODE_READONLY, nullptr, nullptr);
  hb_face_t* face = hb_face_create(blob, 0);
  hb_font_t* font = hb_font_create(face);
  unsigned upem = hb_face_get_upem(face);
  hb_font_set_scale(font, upem, upem);
  if (axis_count > 0) {
    hb_variation_t* variations =
        static_cast<hb_variation_t*>(hb_malloc(sizeof(hb_variation_t) * axis_count));
    if (variations == nullptr) {
      hb_font_destroy(font);
      hb_face_destroy(face);
      hb_blob_destroy(blob);
      return -2;
    }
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
  return collected.overflow ? -1 : static_cast<int64_t>(collected.length);
}

/// The nominal glyph of `codepoint` in the font in `data`, or 0 when it has none:
/// `fontHasGlyphSync`'s `glyphIndex(parsed, character) !== 0`.
extern "C" unsigned pd_hb_glyph_index(const void* font_data, size_t font_size, unsigned codepoint) {
  hb_blob_t* blob = hb_blob_create(static_cast<const char*>(font_data), font_size,
                                   HB_MEMORY_MODE_READONLY, nullptr, nullptr);
  hb_face_t* face = hb_face_create(blob, 0);
  hb_font_t* font = hb_font_create(face);
  hb_codepoint_t glyph = 0;
  unsigned found = hb_font_get_nominal_glyph(font, codepoint, &glyph) ? 1u : 0u;
  hb_font_destroy(font);
  hb_face_destroy(face);
  hb_blob_destroy(blob);
  return found ? glyph : 0u;
}

/// The units per em of the font in `data`.
extern "C" unsigned pd_hb_upem(const void* font_data, size_t font_size) {
  hb_blob_t* blob = hb_blob_create(static_cast<const char*>(font_data), font_size,
                                   HB_MEMORY_MODE_READONLY, nullptr, nullptr);
  hb_face_t* face = hb_face_create(blob, 0);
  unsigned upem = hb_face_get_upem(face);
  hb_face_destroy(face);
  hb_blob_destroy(blob);
  return upem;
}

/// Shapes `text` (UTF-16 units) with the font in `data`, writing one
/// `[glyph, cluster, x_advance, x_offset, y_offset]` tuple per glyph into `out`, in font units,
/// as `shapeText` (`harfbuzz.ts`) gives them: UTF-16 clusters, the given direction, language and
/// features over HarfBuzz's defaults. Returns the glyph count, -1 when `capacity` cannot hold
/// them, or -2 when an allocation fails.
extern "C" int64_t pd_hb_shape(const void* font_data, size_t font_size, const unsigned* axis_tags,
                               const float* axis_values, size_t axis_count, int has_direction, int rtl,
                               const char* language, const unsigned* feature_tags,
                               const unsigned* feature_values, const unsigned* feature_starts,
                               const unsigned* feature_ends, size_t feature_count,
                               const unsigned short* text, size_t text_length, double* out,
                               size_t capacity) {
  hb_blob_t* blob = hb_blob_create(static_cast<const char*>(font_data), font_size,
                                   HB_MEMORY_MODE_READONLY, nullptr, nullptr);
  hb_face_t* face = hb_face_create(blob, 0);
  hb_font_t* font = hb_font_create(face);
  unsigned upem = hb_face_get_upem(face);
  hb_font_set_scale(font, upem, upem);
  if (axis_count > 0) {
    hb_variation_t* variations =
        static_cast<hb_variation_t*>(hb_malloc(sizeof(hb_variation_t) * axis_count));
    if (variations == nullptr) {
      hb_font_destroy(font);
      hb_face_destroy(face);
      hb_blob_destroy(blob);
      return -2;
    }
    for (size_t index = 0; index < axis_count; index++) {
      variations[index].tag = static_cast<hb_tag_t>(axis_tags[index]);
      variations[index].value = static_cast<float>(axis_values[index]);
    }
    hb_font_set_variations(font, variations, axis_count);
    hb_free(variations);
  }
  hb_buffer_t* buffer = hb_buffer_create();
  hb_buffer_add_utf16(buffer, text, static_cast<int>(text_length), 0,
                      static_cast<int>(text_length));
  if (has_direction) {
    hb_buffer_set_direction(buffer, rtl ? HB_DIRECTION_RTL : HB_DIRECTION_LTR);
  }
  if (language != nullptr && language[0] != '\0') {
    hb_buffer_set_language(buffer, hb_language_from_string(language, -1));
  }
  hb_buffer_guess_segment_properties(buffer);
  hb_feature_t* features = nullptr;
  if (feature_count > 0) {
    features = static_cast<hb_feature_t*>(hb_malloc(sizeof(hb_feature_t) * feature_count));
    if (features == nullptr) {
      hb_buffer_destroy(buffer);
      hb_font_destroy(font);
      hb_face_destroy(face);
      hb_blob_destroy(blob);
      return -2;
    }
    for (size_t index = 0; index < feature_count; index++) {
      features[index].tag = static_cast<hb_tag_t>(feature_tags[index]);
      features[index].value = feature_values[index];
      features[index].start = feature_starts[index];
      features[index].end = feature_ends[index];
    }
  }
  hb_shape(font, buffer, features, static_cast<unsigned>(feature_count));
  if (features != nullptr) {
    hb_free(features);
  }
  unsigned count = 0;
  const hb_glyph_info_t* infos = hb_buffer_get_glyph_infos(buffer, &count);
  const hb_glyph_position_t* positions = hb_buffer_get_glyph_positions(buffer, &count);
  int64_t status = static_cast<int64_t>(count);
  if (count * 5 > capacity) {
    status = -1;
  } else {
    for (unsigned index = 0; index < count; index++) {
      out[index * 5] = static_cast<double>(infos[index].codepoint);
      out[index * 5 + 1] = static_cast<double>(infos[index].cluster);
      out[index * 5 + 2] = static_cast<double>(positions[index].x_advance);
      out[index * 5 + 3] = static_cast<double>(positions[index].x_offset);
      out[index * 5 + 4] = static_cast<double>(positions[index].y_offset);
    }
  }
  hb_buffer_destroy(buffer);
  hb_font_destroy(font);
  hb_face_destroy(face);
  hb_blob_destroy(blob);
  return status;
}
