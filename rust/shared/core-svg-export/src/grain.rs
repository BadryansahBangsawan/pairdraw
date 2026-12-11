//! `packages/core/src/io/formats/svg/grain.ts`.

use scene_graph::types::{NoiseEffect, NoiseType, TextureEffect};

use crate::filter::{FilterBuilder, flood_color};
use crate::node::{AttrVal, SvgChild, svg};
use crate::paths::{fmt_num, round, round2};

const NOISE_TABLE_STEPS: usize = 100;

const ALPHA_ONLY: &str = "0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1 0";
const ALPHA_TO_RED: &str = "0 0 0 1 0  0 0 0 0 0  0 0 0 0 0  0 0 0 0 1";
const ALPHA_TO_GREEN: &str = "0 0 0 0 0  0 0 0 1 0  0 0 0 0 0  0 0 0 0 1";
const OPAQUE: &str = "1 0 0 0 0  0 1 0 0 0  0 0 1 0 0  0 0 0 127 0";
const ALPHA_TO_RED_OPAQUE: &str = "0 0 0 1 0  0 0 0 0 0  0 0 0 0 0  0 0 0 127 0";
const RED_TO_ALPHA: &str = "0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  1 0 0 0 0";

fn grain_frequency(x: f64, y: f64) -> String {
    let freq = |len: f64| {
        if len > 0.0 {
            fmt_num(round(1.0 / len, 4))
        } else {
            "0".into()
        }
    };
    format!("{} {}", freq(x), freq(y))
}

pub fn noise_density_table(density: f64, mirrored: bool) -> String {
    let stored = f64::from(density as f32);
    let start = (25.0 - 25.0 * stored).floor() as isize;
    let count = (50.0 * stored).floor() as isize + 1;
    let mut steps: Vec<&'static str> = (0..NOISE_TABLE_STEPS)
        .map(|step| {
            let s = step as isize;
            if s >= start && s < start + count {
                "1"
            } else {
                "0"
            }
        })
        .collect();
    if mirrored {
        steps.reverse();
    }
    steps.join(" ")
}

fn merge_nodes(inputs: &[String]) -> Vec<Option<SvgChild>> {
    inputs
        .iter()
        .map(|input| {
            Some(SvgChild::Node(svg(
                "feMergeNode",
                vec![("in", Some(AttrVal::Str(input.clone())))],
                Vec::new(),
            )))
        })
        .collect()
}

pub fn noise_filter(filter: &mut FilterBuilder, effect: &NoiseEffect, input: &str) -> String {
    let grain = &effect.noise;
    let noise = filter.result("noise");
    filter.push(
        "feTurbulence",
        vec![
            ("type", Some(AttrVal::Str("fractalNoise".into()))),
            (
                "baseFrequency",
                Some(AttrVal::Str(grain_frequency(
                    grain.noise_size.x,
                    grain.noise_size.y,
                ))),
            ),
            ("stitchTiles", Some(AttrVal::Str("stitch".into()))),
            ("numOctaves", Some(AttrVal::Num(3.0))),
            (
                "seed",
                Some(AttrVal::Num(grain.seed.value().copied().unwrap_or(0.0))),
            ),
            ("result", Some(AttrVal::Str(noise.clone()))),
        ],
        Vec::new(),
    );
    let merged = filter.result("noiseMerge");
    if grain.noise_type == NoiseType::Multitone {
        let colored = filter.result("multitone");
        let linear = |tag: &str| {
            Some(SvgChild::Node(svg(
                tag,
                vec![
                    ("type", Some(AttrVal::Str("linear".into()))),
                    ("slope", Some(AttrVal::Num(2.0))),
                    ("intercept", Some(AttrVal::Num(-0.5))),
                ],
                Vec::new(),
            )))
        };
        filter.push(
            "feComponentTransfer",
            vec![
                ("in", Some(AttrVal::Str(noise))),
                ("result", Some(AttrVal::Str(colored.clone()))),
            ],
            vec![
                linear("feFuncR"),
                linear("feFuncG"),
                linear("feFuncB"),
                Some(SvgChild::Node(svg(
                    "feFuncA",
                    vec![
                        ("type", Some(AttrVal::Str("discrete".into()))),
                        (
                            "tableValues",
                            Some(AttrVal::Str(noise_density_table(grain.density, false))),
                        ),
                    ],
                    Vec::new(),
                ))),
            ],
        );
        let clipped = filter.result("noiseClipped");
        filter.push(
            "feComposite",
            vec![
                ("in", Some(AttrVal::Str(colored))),
                ("in2", Some(AttrVal::Str(input.to_owned()))),
                ("operator", Some(AttrVal::Str("in".into()))),
                ("result", Some(AttrVal::Str(clipped.clone()))),
            ],
            Vec::new(),
        );
        let faded = filter.result("noiseColor");
        filter.push(
            "feComponentTransfer",
            vec![
                ("in", Some(AttrVal::Str(clipped))),
                ("result", Some(AttrVal::Str(faded.clone()))),
            ],
            vec![Some(SvgChild::Node(svg(
                "feFuncA",
                vec![
                    ("type", Some(AttrVal::Str("table".into()))),
                    (
                        "tableValues",
                        Some(AttrVal::Str(format!(
                            "0 {}",
                            fmt_num(round2(grain.opacity.value().copied().unwrap_or(1.0)))
                        ))),
                    ),
                ],
                Vec::new(),
            )))],
        );
        filter.push(
            "feMerge",
            vec![("result", Some(AttrVal::Str(merged.clone())))],
            merge_nodes(&[input.to_owned(), faded]),
        );
        return merged;
    }

    let alpha = filter.result("alphaNoise");
    filter.push(
        "feColorMatrix",
        vec![
            ("in", Some(AttrVal::Str(noise))),
            ("type", Some(AttrVal::Str("luminanceToAlpha".into()))),
            ("result", Some(AttrVal::Str(alpha.clone()))),
        ],
        Vec::new(),
    );
    let mut tones = vec![(effect.color.clone(), false)];
    if grain.noise_type == NoiseType::Duotone {
        tones.push((
            grain
                .secondary_color
                .value()
                .cloned()
                .unwrap_or_else(|| effect.color.clone()),
            true,
        ));
    }
    let mut merge_list = vec![input.to_owned()];
    for (color, mirrored) in tones {
        let band = filter.result("noiseBand");
        filter.push(
            "feComponentTransfer",
            vec![
                ("in", Some(AttrVal::Str(alpha.clone()))),
                ("result", Some(AttrVal::Str(band.clone()))),
            ],
            vec![Some(SvgChild::Node(svg(
                "feFuncA",
                vec![
                    ("type", Some(AttrVal::Str("discrete".into()))),
                    (
                        "tableValues",
                        Some(AttrVal::Str(noise_density_table(grain.density, mirrored))),
                    ),
                ],
                Vec::new(),
            )))],
        );
        let clipped = filter.result("noiseClipped");
        filter.push(
            "feComposite",
            vec![
                ("in", Some(AttrVal::Str(band))),
                ("in2", Some(AttrVal::Str(input.to_owned()))),
                ("operator", Some(AttrVal::Str("in".into()))),
                ("result", Some(AttrVal::Str(clipped.clone()))),
            ],
            Vec::new(),
        );
        let flood = filter.result("noiseFlood");
        let fc = flood_color(&color, filter.color_space, &filter.document_color_space);
        filter.push(
            "feFlood",
            vec![
                ("flood-color", Some(AttrVal::Str(fc))),
                ("flood-opacity", Some(AttrVal::Num(round2(color.a)))),
                ("result", Some(AttrVal::Str(flood.clone()))),
            ],
            Vec::new(),
        );
        let colored = filter.result("noiseColor");
        filter.push(
            "feComposite",
            vec![
                ("in", Some(AttrVal::Str(flood))),
                ("in2", Some(AttrVal::Str(clipped))),
                ("operator", Some(AttrVal::Str("in".into()))),
                ("result", Some(AttrVal::Str(colored.clone()))),
            ],
            Vec::new(),
        );
        merge_list.push(colored);
    }
    filter.push(
        "feMerge",
        vec![("result", Some(AttrVal::Str(merged.clone())))],
        merge_nodes(&merge_list),
    );
    merged
}

pub fn texture_filter(filter: &mut FilterBuilder, effect: &TextureEffect, input: &str) -> String {
    let grain = &effect.texture;
    let frequency = grain_frequency(grain.noise_size.x, grain.noise_size.y);
    let scale = round2(effect.radius * 2.0);
    let base_seed = grain.seed.value().copied().unwrap_or(0.0);

    let displace = |f: &mut FilterBuilder, into: &str, by: &str, res: &str| {
        f.push(
            "feDisplacementMap",
            vec![
                ("in", Some(AttrVal::Str(into.to_owned()))),
                ("in2", Some(AttrVal::Str(by.to_owned()))),
                ("scale", Some(AttrVal::Num(scale))),
                ("xChannelSelector", Some(AttrVal::Str("R".into()))),
                ("yChannelSelector", Some(AttrVal::Str("G".into()))),
                ("width", Some(AttrVal::Str("100%".into()))),
                ("height", Some(AttrVal::Str("100%".into()))),
                ("result", Some(AttrVal::Str(res.to_owned()))),
            ],
            Vec::new(),
        );
    };
    let turbulence = |f: &mut FilterBuilder, seed_off: f64, res: &str| {
        f.push(
            "feTurbulence",
            vec![
                ("type", Some(AttrVal::Str("fractalNoise".into()))),
                ("baseFrequency", Some(AttrVal::Str(frequency.clone()))),
                ("numOctaves", Some(AttrVal::Num(3.0))),
                ("seed", Some(AttrVal::Num(base_seed + seed_off))),
                ("result", Some(AttrVal::Str(res.to_owned()))),
            ],
            Vec::new(),
        );
    };
    let matrix = |f: &mut FilterBuilder, into: &str, values: &str, res: &str| {
        f.push(
            "feColorMatrix",
            vec![
                ("in", Some(AttrVal::Str(into.to_owned()))),
                ("type", Some(AttrVal::Str("matrix".into()))),
                ("values", Some(AttrVal::Str(values.to_owned()))),
                ("result", Some(AttrVal::Str(res.to_owned()))),
            ],
            Vec::new(),
        );
    };
    let arithmetic = |f: &mut FilterBuilder, into: &str, by: &str, k: [f64; 4], res: &str| {
        f.push(
            "feComposite",
            vec![
                ("in", Some(AttrVal::Str(into.to_owned()))),
                ("in2", Some(AttrVal::Str(by.to_owned()))),
                ("operator", Some(AttrVal::Str("arithmetic".into()))),
                ("k1", Some(AttrVal::Num(k[0]))),
                ("k2", Some(AttrVal::Num(k[1]))),
                ("k3", Some(AttrVal::Num(k[2]))),
                ("k4", Some(AttrVal::Num(k[3]))),
                ("result", Some(AttrVal::Str(res.to_owned()))),
            ],
            Vec::new(),
        );
    };
    let composite = |f: &mut FilterBuilder, into: &str, by: &str, op: &str, res: &str| {
        f.push(
            "feComposite",
            vec![
                ("in", Some(AttrVal::Str(into.to_owned()))),
                ("in2", Some(AttrVal::Str(by.to_owned()))),
                ("operator", Some(AttrVal::Str(op.to_owned()))),
                ("result", Some(AttrVal::Str(res.to_owned()))),
            ],
            Vec::new(),
        );
    };
    let gamma = |f: &mut FilterBuilder, into: &str, res: &str| {
        f.push(
            "feComponentTransfer",
            vec![
                ("in", Some(AttrVal::Str(into.to_owned()))),
                ("result", Some(AttrVal::Str(res.to_owned()))),
            ],
            vec![Some(SvgChild::Node(svg(
                "feFuncA",
                vec![
                    ("type", Some(AttrVal::Str("gamma".into()))),
                    ("exponent", Some(AttrVal::Num(0.2))),
                ],
                Vec::new(),
            )))],
        );
    };

    if !grain.clip_to_shape {
        let noise = filter.result("textureNoise");
        turbulence(filter, 0.0, &noise);
        let displaced = filter.result("texture");
        displace(filter, input, &noise, &displaced);
        return displaced;
    }

    let noise_x = filter.result("displacementX");
    let noise_y = filter.result("displacementY");
    turbulence(filter, 0.0, &noise_x);
    turbulence(filter, 1.0, &noise_y);
    let x_red = filter.result("displacementXRed");
    matrix(filter, &noise_x, ALPHA_TO_RED, &x_red);
    let y_green = filter.result("displacementYGreen");
    matrix(filter, &noise_y, ALPHA_TO_GREEN, &y_green);
    let xy = filter.result("displacementXY");
    arithmetic(filter, &x_red, &y_green, [0.0, 1.0, 1.0, 0.0], &xy);
    let first_pass = filter.result("firstPass");
    displace(filter, input, &xy, &first_pass);
    let first_alpha = filter.result("firstPassAlpha");
    matrix(filter, &first_pass, ALPHA_ONLY, &first_alpha);
    let displaced_alpha = filter.result("sourceDisplacedAlpha");
    gamma(filter, &first_alpha, &displaced_alpha);
    let input_alpha_only = filter.result("inputAlphaOnly");
    matrix(filter, input, ALPHA_ONLY, &input_alpha_only);
    let input_alpha = filter.result("inputSourceAlpha");
    gamma(filter, &input_alpha_only, &input_alpha);
    let alphas = filter.result("displacementAlphasMultiplied");
    arithmetic(
        filter,
        &displaced_alpha,
        &input_alpha,
        [1.0, 0.0, 0.0, 0.0],
        &alphas,
    );
    let centering = filter.result("centeringAdjustment");
    arithmetic(filter, &alphas, &alphas, [0.0, 0.0, -0.5, 0.5], &centering);

    let mut final_channel = |noise: &str, values: &str, label: &str| {
        let weighted = filter.result(&format!("{label}Weighted"));
        arithmetic(filter, noise, &alphas, [1.0, 0.0, 0.0, 0.0], &weighted);
        let centered = filter.result(&format!("{label}Centered"));
        arithmetic(
            filter,
            &centering,
            &weighted,
            [0.0, 1.0, 1.0, 0.0],
            &centered,
        );
        let fin = filter.result(&format!("{label}Final"));
        matrix(filter, &centered, values, &fin);
        fin
    };
    let x_final = final_channel(&noise_x, ALPHA_TO_RED, "displacementX");
    let y_final = final_channel(&noise_y, ALPHA_TO_GREEN, "displacementY");
    let combined = filter.result("displacementCombined");
    arithmetic(filter, &x_final, &y_final, [0.0, 1.0, 1.0, 0.0], &combined);
    let map = filter.result("displacementMap");
    composite(filter, &combined, &alphas, "in", &map);
    let neutral = filter.result("neutral");
    filter.push(
        "feFlood",
        vec![
            (
                "flood-color",
                Some(AttrVal::Str("rgb(127, 127, 127)".into())),
            ),
            ("flood-opacity", Some(AttrVal::Num(1.0))),
            ("result", Some(AttrVal::Str(neutral.clone()))),
        ],
        Vec::new(),
    );
    let outside = filter.result("neutralOutside");
    composite(filter, &neutral, &alphas, "out", &outside);
    let map_with_bg = filter.result("displacementMapWithBg");
    composite(filter, &outside, &map, "over", &map_with_bg);

    let displaced = filter.result("displacedImage");
    displace(filter, input, &map_with_bg, &displaced);
    let opaque = filter.result("imageOpaque");
    matrix(filter, input, OPAQUE, &opaque);
    let displaced_opaque = filter.result("displacedImageOpaque");
    displace(filter, &opaque, &map_with_bg, &displaced_opaque);
    let displaced_red = filter.result("displacedImageRed");
    matrix(filter, &displaced, ALPHA_TO_RED_OPAQUE, &displaced_red);
    let input_red = filter.result("inputRed");
    matrix(filter, input, ALPHA_TO_RED_OPAQUE, &input_red);
    let transparency_red = filter.result("transparencyRedMap");
    composite(
        filter,
        &displaced_red,
        &input_red,
        "atop",
        &transparency_red,
    );
    let transparency = filter.result("transparencyAlphaMap");
    matrix(filter, &transparency_red, RED_TO_ALPHA, &transparency);
    let layered = filter.result("textureLayered");
    composite(filter, &displaced_opaque, &opaque, "over", &layered);
    let textured = filter.result("texture");
    composite(filter, &layered, &transparency, "in", &textured);
    textured
}
