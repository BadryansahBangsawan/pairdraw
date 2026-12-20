//! `easing.ts`, `pointer.ts`, `reactions.ts` (`sameReaction`), `session.ts` and `timeline.ts`
//! helpers, with the scene graph's easing constants they read.

use scene_graph::types::PrototypeEasingType as Easing;

use super::rt::*;

/// `DEFAULT_PROTOTYPE_EASING`.
const DEFAULT_EASING: Easing = Easing::EaseOut;

/// `PROTOTYPE_EASING_CURVES`.
const CURVES: [(Easing, [f64; 4]); 7] = [
    (Easing::Linear, [0.0, 0.0, 1.0, 1.0]),
    (Easing::EaseIn, [0.42, 0.0, 1.0, 1.0]),
    (Easing::EaseOut, [0.0, 0.0, 0.58, 1.0]),
    (Easing::EaseInAndOut, [0.42, 0.0, 0.58, 1.0]),
    (Easing::EaseInBack, [0.36, 0.0, 0.66, -0.56]),
    (Easing::EaseOutBack, [0.34, 1.56, 0.64, 1.0]),
    (Easing::EaseInAndOutBack, [0.68, -0.6, 0.32, 1.6]),
];

/// `PROTOTYPE_SPRING_PRESETS`: mass, stiffness, damping, initial velocity.
const SPRINGS: [(Easing, [f64; 4]); 4] = [
    (Easing::Gentle, [1.0, 100.0, 15.0, 0.0]),
    (Easing::Quick, [1.0, 200.0, 20.0, 0.0]),
    (Easing::Bouncy, [1.0, 300.0, 10.0, 0.0]),
    (Easing::Slow, [1.0, 50.0, 15.0, 0.0]),
];

/// What `Object.prototype` holds: `key in object` finds these on every plain object.
const PROTOTYPE_KEYS: [&str; 12] = [
    "constructor",
    "__defineGetter__",
    "__defineSetter__",
    "hasOwnProperty",
    "__lookupGetter__",
    "__lookupSetter__",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "__proto__",
    "toLocaleString",
];

/// `key in PROTOTYPE_SPRING_PRESETS`, and the preset when it is one of its own.
fn spring_preset(key: &V) -> R<(bool, Option<[f64; 4]>)> {
    let k = key_of(key)?;
    let own = SPRINGS
        .iter()
        .find(|(name, _)| name.as_str() == k)
        .map(|(_, s)| *s);
    Ok((own.is_some() || PROTOTYPE_KEYS.contains(&k.as_str()), own))
}

fn curve_of(key: &V) -> R<Option<[f64; 4]>> {
    let k = key_of(key)?;
    Ok(CURVES
        .iter()
        .find(|(name, _)| name.as_str() == k)
        .map(|(_, c)| *c))
}

fn bezier(t: f64, p1: f64, p2: f64) -> f64 {
    3.0 * (1.0 - t) * (1.0 - t) * t * p1 + 3.0 * (1.0 - t) * t * t * p2 + t * t * t
}

fn exp(x: f64) -> f64 {
    x.exp()
}

fn spring_at(spring: &V, progress: f64, duration: f64) -> R<f64> {
    use ferrigura_jsmath::node::{cos, sin};
    let time = progress * duration;
    let mass = super::rt::destructure(spring, "mass", "spring")?;
    let stiffness = get(spring, "stiffness")?;
    let damping = get(spring, "damping")?;
    let velocity = get(spring, "initialVelocity")?;
    if le(&mass, &num(0.0))? || le(&stiffness, &num(0.0))? {
        return Ok(progress);
    }
    let (m, k) = (arith(&mass)?, arith(&stiffness)?);
    let omega = (k / m).sqrt();
    let zeta = arith(&damping)? / (2.0 * (k * m).sqrt());
    if zeta < 1.0 {
        let damped = omega * (1.0 - zeta * zeta).sqrt();
        let lead = arith(&add(&num(zeta * omega), &velocity)?)?;
        return Ok(1.0
            - exp(-zeta * omega * time)
                * (cos(damped * time) + (lead / damped) * sin(damped * time)));
    }
    if zeta == 1.0 {
        let lead = arith(&add(&num(omega), &velocity)?)?;
        return Ok(1.0 - exp(-omega * time) * (1.0 + lead * time));
    }
    let root = omega * (zeta * zeta - 1.0).sqrt();
    let r1 = -zeta * omega + root;
    let r2 = -zeta * omega - root;
    let e1 = exp(r1 * time);
    let e2 = exp(r2 * time);
    Ok(1.0 + (r2 * e1 - r1 * e2) / (r1 - r2) + (arith(&velocity)? * (e1 - e2)) / (r1 - r2))
}

pub fn ease(easing: &V, progress: f64, playback: &V) -> R<f64> {
    if progress <= 0.0 {
        return Ok(0.0);
    }
    if progress >= 1.0 {
        return Ok(1.0);
    }
    let kind = if nullish(easing) {
        s(DEFAULT_EASING.as_str())
    } else {
        easing.clone()
    };
    let custom_spring = eq(&kind, &s(Easing::CustomSpring.as_str()));
    let (is_preset, preset) = if custom_spring {
        (false, None)
    } else {
        spring_preset(&kind)?
    };
    if custom_spring || is_preset {
        let spring = if custom_spring {
            let own = get(playback, "spring")?;
            if nullish(&own) {
                spring_value(SPRINGS[0].1)
            } else {
                own
            }
        } else {
            preset.map_or(V::Undefined, spring_value)
        };
        let duration = get(playback, "duration")?;
        let duration = if nullish(&duration) {
            0.45
        } else {
            arith(&duration)?
        };
        return spring_at(&spring, progress, duration);
    }
    let curve = if eq(&kind, &s(Easing::CustomCubicBezier.as_str())) {
        let c = get(playback, "curve")?;
        if truthy(&c) { Some(c) } else { None }
    } else {
        None
    };
    let [x1, y1, x2, y2] = match &curve {
        Some(c) => [get(c, "x1")?, get(c, "y1")?, get(c, "x2")?, get(c, "y2")?],
        None => {
            let points = curve_of(&kind)?.unwrap_or(CURVES[2].1);
            points.map(num)
        }
    };
    if eq(&x1, &y1) && eq(&x2, &y2) {
        return Ok(progress);
    }
    let (x1, x2, y1, y2) = (arith(&x1)?, arith(&x2)?, arith(&y1)?, arith(&y2)?);
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..32 {
        let middle = (low + high) / 2.0;
        if bezier(middle, x1, x2) < progress {
            low = middle;
        } else {
            high = middle;
        }
    }
    Ok(bezier((low + high) / 2.0, y1, y2))
}

fn spring_value(p: [f64; 4]) -> V {
    obj(vec![
        ("mass", num(p[0])),
        ("stiffness", num(p[1])),
        ("damping", num(p[2])),
        ("initialVelocity", num(p[3])),
    ])
}

pub fn easing_at(a: &[V]) -> R<V> {
    let playback = arg_or(a, 2, V::Object(JsObject::new()));
    Ok(num(ease(&arg(a, 0), n(&arg(a, 1))?, &playback)?))
}

fn string_of(v: &V) -> R<String> {
    key_of(v)
}

pub fn easing_css(a: &[V]) -> R<V> {
    let (easing, curve) = (arg(a, 0), arg(a, 1));
    if eq(&easing, &s(Easing::CustomCubicBezier.as_str())) && truthy(&curve) {
        let x1 = string_of(&get(&curve, "x1")?)?;
        let y1 = string_of(&get(&curve, "y1")?)?;
        let x2 = string_of(&get(&curve, "x2")?)?;
        let y2 = string_of(&get(&curve, "y2")?)?;
        return Ok(s(&format!("cubic-bezier({x1}, {y1}, {x2}, {y2})")));
    }
    if eq(&easing, &s(Easing::CustomSpring.as_str()))
        || (!matches!(easing, V::Undefined) && spring_preset(&easing)?.0)
    {
        return Ok(s("ease-out"));
    }
    let kind = if nullish(&easing) {
        s(DEFAULT_EASING.as_str())
    } else {
        easing
    };
    let [x1, y1, x2, y2] = curve_of(&kind)?.unwrap_or(CURVES[2].1);
    if x1 == y1 && x2 == y2 {
        return Ok(s("linear"));
    }
    let f = js_json::number_to_string;
    Ok(s(&format!(
        "cubic-bezier({}, {}, {}, {})",
        f(x1),
        f(y1),
        f(x2),
        f(y2)
    )))
}

pub fn path_changes(a: &[V]) -> R<V> {
    let (before, after) = (arg(a, 0), arg(a, 1));
    let mut shared = 0.0;
    while shared < len(&before)?
        && shared < len(&after)?
        && eq(&at(&before, &num(shared))?, &at(&after, &num(shared))?)
    {
        shared += 1.0;
    }
    let k = shared as usize;
    let mut left = array(&before, "slice", "before")?
        .get(k..)
        .map(<[V]>::to_vec)
        .unwrap_or_default();
    left.reverse();
    let entered = array(&after, "slice", "after")?
        .get(k..)
        .map(<[V]>::to_vec)
        .unwrap_or_default();
    Ok(obj(vec![("left", arr(left)), ("entered", arr(entered))]))
}

pub fn pointer_left_trigger(a: &[V]) -> R<V> {
    let (path, id) = (arg(a, 0), arg(a, 1));
    let found = match &path {
        V::String(u) => {
            let needle = js_value::ops::to_js_string(&id)?;
            needle.is_empty() || u.windows(needle.len()).any(|w| w == needle.as_slice())
        }
        _ => array(&path, "includes", "basePath")?
            .iter()
            .any(|item| same(item, &id)),
    };
    Ok(V::Bool(!found))
}

/// es-toolkit's `isEqual` over the values the bindings pass.
pub fn is_equal(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::Number(x), V::Number(y)) => x == y || (x.is_nan() && y.is_nan()),
        (V::Array(x), V::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| is_equal(p, q))
        }
        (V::Object(x), V::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| is_equal(v, w)))
        }
        (V::Map(x), V::Map(y)) => {
            x.len() == y.len()
                && x.iter().all(|(k, v)| {
                    y.iter()
                        .find(|(k2, _)| same(k, k2))
                        .is_some_and(|(_, w)| is_equal(v, w))
                })
        }
        (V::Set(x), V::Set(y)) => {
            let mut rest: Vec<&V> = y.iter().collect();
            x.len() == y.len()
                && x.iter()
                    .all(|v| match rest.iter().position(|w| is_equal(v, w)) {
                        Some(i) => {
                            rest.remove(i);
                            true
                        }
                        None => false,
                    })
        }
        (V::Bytes(x), V::Bytes(y)) | (V::Buffer(x), V::Buffer(y)) => x == y,
        (V::Date(x), V::Date(y)) => x == y,
        _ => eq(a, b),
    }
}

pub fn omit_id(v: &V) -> V {
    let mut o = spread(v);
    o.remove("id");
    V::Object(o)
}

pub fn same_reaction(a: &[V]) -> R<V> {
    Ok(V::Bool(is_equal(
        &omit_id(&arg(a, 0)),
        &omit_id(&arg(a, 1)),
    )))
}

pub fn primary_action(a: &[V]) -> R<V> {
    let first = get(&get(&arg(a, 0), "actions")?, "0")?;
    Ok(if nullish(&first) { V::Null } else { first })
}

fn session(frame: V) -> V {
    obj(vec![
        ("frameId", frame.clone()),
        ("startFrameId", frame),
        ("history", arr(vec![])),
        ("overlays", arr(vec![])),
    ])
}

pub fn start_session(a: &[V]) -> R<V> {
    Ok(session(arg(a, 0)))
}

pub fn shown_frame(a: &[V]) -> R<V> {
    let sess = arg(a, 0);
    let last = at_method(&get(&sess, "overlays")?, &num(-1.0), "session.overlays")?;
    if nullish(&last) {
        get(&sess, "frameId")
    } else {
        Ok(last)
    }
}

pub fn restart_session(a: &[V]) -> R<V> {
    Ok(session(get(&arg(a, 0), "startFrameId")?))
}

pub fn ms(action: &V) -> R<f64> {
    if !eq(&get(action, "type")?, &s("NODE"))
        || eq(&get(&get(action, "transition")?, "type")?, &s("INSTANT"))
    {
        return Ok(0.0);
    }
    let duration = arith(&get(&get(action, "transition")?, "duration")?)?;
    Ok(max(0.0, duration * 1000.0))
}

pub fn transition_ms(a: &[V]) -> R<V> {
    Ok(num(ms(&arg(a, 0))?))
}

pub fn animation_for(a: &[V]) -> R<V> {
    let (sess, action) = (arg(a, 0), arg(a, 1));
    if ms(&action)? == 0.0 || !eq(&get(&action, "type")?, &s("NODE")) {
        return Ok(s("cut"));
    }
    if !eq(
        &get(&get(&action, "transition")?, "type")?,
        &s("SMART_ANIMATE"),
    ) {
        return Ok(s("dissolve"));
    }
    if eq(&get(&action, "navigation")?, &s("CHANGE_TO")) {
        return Ok(s("smart"));
    }
    let smart = eq(&get(&action, "navigation")?, &s("NAVIGATE"))
        && eq(&get(&get(&sess, "overlays")?, "length")?, &num(0.0));
    Ok(s(if smart { "smart" } else { "dissolve" }))
}

pub fn dissolve_easing(a: &[V]) -> R<V> {
    let playback = V::Object(JsObject::new());
    Ok(num(ease(
        &s(Easing::EaseOut.as_str()),
        n(&arg(a, 0))?,
        &playback,
    )?))
}

pub fn session_draw_key(a: &[V]) -> R<V> {
    let sess = arg(a, 0);
    let mut items = vec![get(&sess, "frameId")?];
    items.extend(iterate(&get(&sess, "overlays")?, "session.overlays")?);
    let mut out: Vec<u16> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        if i > 0 {
            out.push(u16::from(b' '));
        }
        if !nullish(item) {
            out.extend(js_value::ops::to_js_string(item)?);
        }
    }
    Ok(V::String(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_easing_returns_progress() {
        assert_eq!(
            ease(&s("LINEAR"), 0.3, &V::Object(JsObject::new())),
            Ok(0.3)
        );
    }

    #[test]
    fn css_names_linear_and_presets() {
        assert_eq!(easing_css(&[s("LINEAR")]), Ok(s("linear")));
        assert_eq!(easing_css(&[s("BOUNCY")]), Ok(s("ease-out")));
        assert_eq!(
            easing_css(&[V::Undefined]),
            Ok(s("cubic-bezier(0, 0, 0.58, 1)"))
        );
    }
}
