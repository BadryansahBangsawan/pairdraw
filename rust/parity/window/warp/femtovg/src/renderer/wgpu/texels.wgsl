
// Reading an image texel by texel, for a driver that draws on the processor
// and looks a sampler up anew at every pixel (see `reads_texels`). `how` is
// what the image's sampler would do: 1 and 2 repeat across and down, 4 takes
// the nearest texel, 8 goes between the levels.
fn texelAt(image: texture_2d<f32>, at: vec2<f32>, size: vec2<f32>, how: u32, level: i32) -> vec4<f32> {
    var texel = at;
    if ((how & 1u) != 0u) { texel.x -= size.x * floor(texel.x / size.x); }
    if ((how & 2u) != 0u) { texel.y -= size.y * floor(texel.y / size.y); }
    return textureLoad(image, vec2<i32>(clamp(texel, vec2<f32>(0.0), size - 1.0)), level);
}

fn readLevel(image: texture_2d<f32>, uv: vec2<f32>, how: u32, level: i32) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(image, level));
    if ((how & 4u) != 0u) {
        return texelAt(image, floor(uv * size), size, how, level);
    }
    // Weights of 8 bits, as a sampler has: a texel drawn onto its own pixel
    // is then read alone.
    let at = floor((uv * size - 0.5) * 256.0 + 0.5) / 256.0;
    let first = floor(at);
    let part = at - first;
    let corner = texelAt(image, first, size, how, level);
    if (all(part == vec2<f32>(0.0))) {
        return corner;
    }
    let right = texelAt(image, first + vec2<f32>(1.0, 0.0), size, how, level);
    let below = texelAt(image, first + vec2<f32>(0.0, 1.0), size, how, level);
    let across = texelAt(image, first + 1.0, size, how, level);
    return mix(mix(corner, right, part.x), mix(below, across, part.x), part.y);
}

fn readImage(image: texture_2d<f32>, uv: vec2<f32>, how: u32, bias: f32) -> vec4<f32> {
    let last = i32(textureNumLevels(image)) - 1;
    let size = vec2<f32>(textureDimensions(image, 0));
    let step = max(length(dpdx(uv) * size), length(dpdy(uv) * size));
    var level = clamp(log2(max(step, 0.0001)) + bias, 0.0, f32(last));
    if ((how & 12u) != 8u) {
        level = floor(level + 0.5);
    }
    let larger = i32(floor(level));
    let color = readLevel(image, uv, how, larger);
    if (fract(level) == 0.0) {
        return color;
    }
    return mix(color, readLevel(image, uv, how, larger + 1), fract(level));
}
