
// The two images of a draw. How each is read comes as the fraction of the
// shader type, in 256ths, which the type itself drops.
fn readHow() -> u32 {
    return u32(fract(params.shader_type) * 256.0 + 0.5);
}

fn readDrawImage(uv: vec2<f32>, bias: f32) -> vec4<f32> {
    return readImage(image_texture, uv, readHow() & 15u, bias);
}

fn readGlyphs(uv: vec2<f32>) -> vec4<f32> {
    return readLevel(glyph_texture, uv, readHow() >> 4u, 0);
}

// For what is drawn at the size it has or has no levels.
fn readDrawImageAt(uv: vec2<f32>) -> vec4<f32> {
    return readLevel(image_texture, uv, readHow() & 15u, 0);
}
