
// The two images of a draw, where neither has levels or is drawn smaller than
// it is.
fn readDrawImage(uv: vec2<f32>) -> vec4<f32> {
    return readLevel(image_texture, uv, DRAW_IMAGE, 0);
}

fn readDrawGlyphs(uv: vec2<f32>) -> vec4<f32> {
    return readLevel(glyph_texture, uv, DRAW_GLYPHS, 0);
}
