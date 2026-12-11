// The glass body plus its sibling layers (edge highlight, tint).
//
// Inputs: the group's field texture, the backdrop composite, the group's
// capture (a full mip chain at the members' shared capture scale) and one
// recipe per member. Output: the backdrop with the composited glass.
//
// Colour math runs on premultiplied Display P3-encoded values (the
// specification's compositing space), unpremultiplied around the colour
// operations.

struct Recipe {
    shifts: vec4<f32>,        // primary shift, primary depth, rim shift, rim depth
    rim: vec4<f32>,           // rim ramp r0, r1, rim mix, blur radius
    blur_depths: vec4<f32>,   // d0..d3
    blur_gains: vec4<f32>,    // g0..g3
    haze: vec4<f32>,          // radius, min weight, max weight, mix
    limit_grade: vec4<f32>,   // luminance limit, grade mix, -, -
    grade: vec4<f32>,         // floor, ceiling, chroma, -
    wash: vec4<f32>,          // straight rgb, wash alpha
    ambient: vec4<f32>,       // shift, depth, blur radius, strength
    ambient_misc: vec4<f32>,  // ramp e0, e1, favours light, -
    ambient_grade: vec4<f32>, // floor, ceiling, chroma, -
    contour: vec4<f32>,       // density, shift, softness, width
    contour_misc: vec4<f32>,  // clip, touch x, touch y, has touch
    border_a: vec4<f32>,      // strength, bearing, band width, band offset
    border_b: vec4<f32>,      // aperture, colour bias, -, -
    cast_a: vec4<f32>,        // shift x, y, falloff, density
    cast_b: vec4<f32>,        // gain, exterior span, channel ceiling, -
    hl_a: vec4<f32>,          // inner fade, first gain, second gain, aperture
    hl_b: vec4<f32>,          // first bearing, second bearing, knee, press progress
    hl_bb: vec4<f32>,         // glow gain, width, aperture, has tint
    hl_first: vec4<f32>,      // straight rgba
    hl_second: vec4<f32>,     // straight rgba
    tint: vec4<f32>,          // straight rgb, effective alpha
}

struct ElementShape {
    rect: vec4<f32>,          // x, y, w, h in pt
    radii: vec4<f32>,         // TL, TR, BR, BL
    params: vec4<f32>,        // curve (0 circular, 1 continuous), ellipse bend, -, -
}

struct MaterialUniforms {
    // scene width pt, scene height pt, px per pt, capture max lod
    scene: vec4<f32>,
    // display peak, the capture's texels per pt, continuous exponent, -
    misc: vec4<f32>,
    // region min pt, region size pt: the pass runs on a patch covering the
    // group's bounds plus reach, and the capture covers the same rect
    region: vec4<f32>,
    // region origin px (field texel offset), -, -
    origin: vec4<f32>,
}

@group(0) @binding(0) var<uniform> uni: MaterialUniforms;
@group(0) @binding(1) var<storage, read> recipes: array<Recipe>;
@group(0) @binding(2) var field_tex: texture_2d<f32>;
@group(0) @binding(3) var backdrop_tex: texture_2d<f32>;
@group(0) @binding(4) var capture_tex: texture_2d<f32>;
@group(0) @binding(5) var linear_sampler: sampler;
@group(0) @binding(6) var<storage, read> elements: array<ElementShape>;

const EPS_ALPHA: f32 = 1e-4;
const HIGHLIGHT_BAND: f32 = 1.5;
const BLEED_RADIUS: f32 = 36.0;

const LUMA_LIMIT_W: vec3<f32> = vec3<f32>(0.22897456, 0.69173852, 0.07928691);
const LUMA_GATE_W: vec3<f32> = vec3<f32>(0.22897456, 0.69173852, 0.07928691);

// ---------------------------------------------------------------- field ---

struct FieldSample {
    d: f32,
    n: vec2<f32>,
    owner: u32,
}

fn load_field(px: vec2<f32>) -> FieldSample {
    let dims = vec2<i32>(textureDimensions(field_tex));
    // `px` are absolute composite px; the field texture is region-local.
    let c = clamp(
        vec2<i32>(floor(px)) - vec2<i32>(uni.origin.xy),
        vec2<i32>(0),
        dims - vec2<i32>(1),
    );
    let v = textureLoad(field_tex, c, 0);
    var s: FieldSample;
    s.d = v.x;
    s.n = v.yz;
    s.owner = u32(max(v.w, 0.0));
    return s;
}

// ------------------------------------------------------------- sampling ---

// The §3 blur of `sigma` level-0 capture texels (blur.wgsl) read on
// pyramid level `level` around `uv`.
fn gaussian_at_level(uv: vec2<f32>, sigma: f32, level: f32) -> vec4<f32> {
    let s = blur_deviation(sigma, level);
    let size = vec2<f32>(textureDimensions(capture_tex, i32(level)));
    // Texel centres sit at integers on this grid.
    let p = uv * size - 0.5;
    let base = floor(p);
    let x = blur_axis(p.x - base.x, s);
    let y = blur_axis(p.y - base.y, s);
    var acc = vec4<f32>(0.0);
    acc = blur_row(acc, base, x, y.offset.x, y.weight.x, size, level);
    acc = blur_row(acc, base, x, y.offset.y, y.weight.y, size, level);
    acc = blur_row(acc, base, x, y.offset.z, y.weight.z, size, level);
    acc = blur_row(acc, base, x, y.offset.w, y.weight.w, size, level);
    var total = 0.0;
    total = blur_row_total(total, x, y.weight.x);
    total = blur_row_total(total, x, y.weight.y);
    total = blur_row_total(total, x, y.weight.z);
    total = blur_row_total(total, x, y.weight.w);
    return acc / total;
}

// One row of the folded grid at row offset `oy` and weight `wy`, added
// to `acc` in the order the reads accumulate.
fn blur_row(
    acc: vec4<f32>,
    base: vec2<f32>,
    x: BlurAxis,
    oy: f32,
    wy: f32,
    size: vec2<f32>,
    level: f32,
) -> vec4<f32> {
    var a = acc;
    a += (x.weight.x * wy) * blur_read((base + vec2<f32>(x.offset.x, oy) + 0.5) / size, level);
    a += (x.weight.y * wy) * blur_read((base + vec2<f32>(x.offset.y, oy) + 0.5) / size, level);
    a += (x.weight.z * wy) * blur_read((base + vec2<f32>(x.offset.z, oy) + 0.5) / size, level);
    a += (x.weight.w * wy) * blur_read((base + vec2<f32>(x.offset.w, oy) + 0.5) / size, level);
    return a;
}

fn blur_read(at: vec2<f32>, level: f32) -> vec4<f32> {
    return textureSampleLevel(capture_tex, linear_sampler, at, level);
}

// §4.1/§4.3/§4.4: the shared capture at `q_pt`, blurred by a Gaussian of
// `sigma_pt` pt — `sigma_pt` times the capture's texels per pt in its
// texels.
fn sample_blurred(q_pt: vec2<f32>, sigma_pt: f32) -> vec4<f32> {
    return sample_blurred_texels(q_pt, sigma_pt * uni.misc.y);
}

// The shared capture at `q_pt`, blurred by a Gaussian of `sigma` level-0
// texels of the capture. The reads run straight through.
fn sample_blurred_texels(q_pt: vec2<f32>, sigma: f32) -> vec4<f32> {
    let uv = (q_pt - uni.region.xy) / uni.region.zw;
    let t = blur_position(sigma, uni.scene.w);
    let level = floor(t);
    return mix(
        gaussian_at_level(uv, sigma, level),
        gaussian_at_level(uv, sigma, min(level + 1.0, uni.scene.w)),
        t - level,
    );
}

fn sample_backdrop(q_pt: vec2<f32>) -> vec4<f32> {
    let uv = q_pt / uni.scene.xy;
    return textureSampleLevel(backdrop_tex, linear_sampler, uv, 0.0);
}

// §3: the quarter-circle lobe, `shift · (1 − sqrt(t·(2 − t)))`,
// `t = sat(−d / depth)`.
fn lobe_at(d: f32, depth: f32, shift: f32) -> f32 {
    return shift * meniscus(-d, depth);
}

// §4.3: the piecewise blur gain through (d_i, g_i), held at the ends;
// equal consecutive depths step.
fn blur_gain(r: Recipe, d: f32) -> f32 {
    let xs = array<f32, 4>(r.blur_depths.x, r.blur_depths.y, r.blur_depths.z, r.blur_depths.w);
    let ys = array<f32, 4>(r.blur_gains.x, r.blur_gains.y, r.blur_gains.z, r.blur_gains.w);
    if d <= xs[0] {
        return ys[0];
    }
    for (var i = 0; i < 3; i += 1) {
        if d < xs[i + 1] {
            let span = xs[i + 1] - xs[i];
            if span <= 1e-6 {
                return ys[i + 1];
            }
            let t = (d - xs[i]) / span;
            return ys[i] + t * (ys[i + 1] - ys[i]);
        }
    }
    return ys[3];
}

// §4.3: the sample's blur radius — the recipe's radius times the gain at
// the refracted depth.
fn blur_radius_at(r: Recipe, d: f32) -> f32 {
    return r.rim.w * blur_gain(r, d);
}

// --------------------------------------------------------------- colour ---

fn unpremultiply(c: vec4<f32>) -> vec3<f32> {
    let a = max(c.a, EPS_ALPHA);
    var s = c.rgb / a;
    s = select(s, vec3<f32>(0.0), abs(s) < vec3<f32>(EPS_ALPHA));
    return s;
}

fn srgb_decode_ch(c: f32) -> f32 {
    let a = abs(c);
    let lin = select(pow((a + 0.055) / 1.055, 2.4), a / 12.92, a <= 0.04045);
    return select(lin, -lin, c < 0.0);
}

fn srgb_encode_ch(c: f32) -> f32 {
    let a = abs(c);
    let enc = select(1.055 * pow(a, 1.0 / 2.4) - 0.055, 12.92 * a, a <= 0.0031308);
    return select(enc, -enc, c < 0.0);
}

fn srgb_decode(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_decode_ch(c.r), srgb_decode_ch(c.g), srgb_decode_ch(c.b));
}

fn srgb_encode(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(srgb_encode_ch(c.r), srgb_encode_ch(c.g), srgb_encode_ch(c.b));
}

// §4.6's grade: the Display P3 YCbCr construction — luma remapped onto
// [floor, ceiling], both chroma channels re-scaled about 0.5 by chroma.
fn apply_grade(grade: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    let y = luma(c);
    let cb = (c.b - y) * (1.0 / 1.8556) + 0.5;
    let cr = (c.r - y) * (1.0 / 1.5748) + 0.5;
    let y2 = grade.x + y * (grade.y - grade.x);
    let cb2 = 0.5 + grade.z * (cb - 0.5);
    let cr2 = 0.5 + grade.z * (cr - 0.5);
    let r = y2 + 1.5748 * (cr2 - 0.5);
    let b = y2 + 1.8556 * (cb2 - 0.5);
    let g = (y2 - 0.22897456 * r - 0.07928691 * b) * (1.0 / 0.69173852);
    return vec3<f32>(r, g, b);
}

fn ease_cubic(t: f32) -> f32 {
    // Cubic bezier with control points (0.61, 0.007) and (0.47, 0.99);
    // x -> y by bisection.
    let p1 = vec2<f32>(0.60938, 0.00663);
    let p2 = vec2<f32>(0.47124, 0.99115);
    var lo = 0.0;
    var hi = 1.0;
    for (var i = 0; i < 12; i += 1) {
        let mid = 0.5 * (lo + hi);
        let u = 1.0 - mid;
        let x = 3.0 * u * u * mid * p1.x + 3.0 * u * mid * mid * p2.x + mid * mid * mid;
        if x < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let s = 0.5 * (lo + hi);
    let u = 1.0 - s;
    return 3.0 * u * u * s * p1.y + 3.0 * u * s * s * p2.y + s * s * s;
}

// ------------------------------------------------------------- material ---

// The §4.2–§4.9 glass body: the straight (unpremultiplied) colour inside
// the silhouette.
fn glass_body(
    r: Recipe,
    elem_size: vec2<f32>,
    p: vec2<f32>,
    d: f32,
    n: vec2<f32>,
    cov: f32,
    px_per_pt: f32,
) -> vec3<f32> {
    // §1.2 / §4.2: the primary sample, refracted by the primary lobe and
    // blurred at its refracted depth; Clear lenses integrate 7 spectral
    // taps across grazing lips (`x < min(0.18 m, 8.0)`).
    let o1 = lobe_at(d, r.shifts.y, r.shifts.x);
    let p1 = p + n * o1;
    let sigma1 = BLUR_SIGMA_PT_PER_RADIUS * blur_radius_at(r, d + o1);
    var C: vec3<f32>;
    let m_elem = min(elem_size.x, elem_size.y);
    let is_clear = r.cast_b.x < 0.2;
    let h_disp = min(0.18 * m_elem, 8.0);
    let mu_disp = meniscus(-d, h_disp);
    if is_clear && mu_disp > 1e-4 {
        let v_disp = n * (2.5 * mu_disp);
        var acc = vec3<f32>(0.0);
        for (var step = 1; step <= 3; step += 1) {
            let k = f32(step) / 3.0;
            let enc = unpremultiply(sample_blurred(p1 + v_disp * k, sigma1));
            acc.r += k * enc.r;
            acc.g += (1.0 - k) * enc.g;
        }
        for (var step = 0; step <= 3; step += 1) {
            let k = f32(step) / 3.0;
            let enc = unpremultiply(sample_blurred(p1 - v_disp * k, sigma1));
            acc.g += (1.0 - k) * enc.g;
            acc.b += k * enc.b;
        }
        C = vec3<f32>(0.5 * acc.r, (1.0 / 3.0) * acc.g, 0.5 * acc.b);
    } else {
        C = unpremultiply(sample_blurred(p1, sigma1));
    }

    // §4.4: the haze — the capture at the pixel blurred by a Gaussian of
    // the haze radius's deviation, unpremultiplied; runs before the
    // rim-sample mix.
    let radius = r.haze.x;
    if radius > 0.0 {
        let F = unpremultiply(sample_blurred(p, HAZE_SIGMA_PT_PER_RADIUS * radius));
        let c1 = r.haze.y * min(C, F)
            + r.haze.z * max(C, F)
            + (1.0 - r.haze.y - r.haze.z) * C;
        C = mix(c1, F, r.haze.w);
    }

    // §4.2: the rim sample and the rim-ramp mix; a rim mix of 0 takes no
    // sample.
    if r.rim.z > 0.0 {
        let o2 = lobe_at(d, r.shifts.w, r.shifts.z);
        let s_rim = unpremultiply(sample_blurred(
            p + n * o2,
            BLUR_SIGMA_PT_PER_RADIUS * blur_radius_at(r, d + o2),
        ));
        let tw = sat((d - r.rim.x) / (r.rim.y - r.rim.x));
        C = mix(C, s_rim, r.rim.z * tw);
    }

    // §4.5: the luminance limit [fitted].
    let lum = dot(LUMA_LIMIT_W, C);
    let a = sat(1.0 - lum * (1.0 - r.limit_grade.x));
    C = mix(vec3<f32>(a * lum), a * C, 1.0 + (1.0 - a) * 0.3);

    // §4.6: the grade — matrix, wash, composite by the grade mix.
    let graded = apply_grade(r.grade.xyz, C);
    C = mix(
        C,
        (1.0 - r.wash.a) * graded + r.wash.a * r.wash.rgb,
        r.limit_grade.y,
    );

    // §4.7: the ambient pickup — a sample pushed out past the contour,
    // graded, gated by the current luma; not clamped.
    let o_b = lobe_at(d, r.ambient.y, r.ambient.x);
    let ambient_sample = apply_grade(
        r.ambient_grade.xyz,
        unpremultiply(sample_blurred_texels(p + n * o_b, ambient_sigma(r.ambient.z))),
    );
    let gate = dot(LUMA_GATE_W, C);
    let k = select(1.0 - gate, gate, r.ambient_misc.z > 0.5);
    let band = sat((d - r.ambient_misc.x) / (r.ambient_misc.y - r.ambient_misc.x));
    let g = band * k * k;
    let w = r.ambient.w * g * g;
    C = mix(C, ambient_sample, w);

    // §4.8: the contour shade — the band of the shifted field's falloff
    // profile lying just inside the shifted contour, limited to the glass
    // coverage by the clip. The shape weight `wR` is taken as 1 for every
    // member [chosen].
    if r.contour.x > 0.0 {
        let f_r = load_field((p - vec2<f32>(0.0, r.contour.y)) * px_per_pt);
        let alpha_r = r.contour.x
            * sat(
                shadow_profile(f_r.d / r.contour.z)
                    - shadow_profile((f_r.d + r.contour.w) / r.contour.z),
            )
            * mix(1.0, cov, r.contour_misc.x);
        C = C * (1.0 - alpha_r);
    }

    return C;
}

// §4.9: lateral opposing lobe weight in [0, 1] around the exterior perimeter.
fn border_lateral(r: Recipe, n: vec2<f32>) -> f32 {
    if r.border_a.x <= 0.0 {
        return 0.0;
    }
    let u = vec2<f32>(sin(r.border_a.y), -cos(r.border_a.y));
    let cs = cos(0.5 * r.border_b.x);
    let q1 = sat((dot(n, u) - cs) / (1.0 - cs));
    let q2 = sat((dot(n, -u) - cs) / (1.0 - cs));
    return q1 / max(1.0 + r.border_a.x * (1.0 - q1), 1e-4)
        + q2 / max(1.0 + r.border_a.x * (1.0 - q2), 1e-4);
}

// §3's falloff profile applied to the shadow's normalized distance.
fn shadow_profile(q: f32) -> f32 {
    return falloff(4.0 * sat(0.17676 * q + 0.5) - 2.0);
}

// Hue-preserving channel ceiling: scales all channels uniformly when the peak
// exceeds `limit` so saturated Display P3 primaries keep their chromaticity.
fn apply_channel_ceiling(c: vec3<f32>, limit: f32) -> vec3<f32> {
    let non_neg = max(c, vec3<f32>(0.0));
    let peak = max(max(non_neg.r, non_neg.g), non_neg.b);
    return select(non_neg, non_neg * (limit / peak), limit > 0.0 && peak > limit);
}

// The §4.12 two-light rim highlight plus the glow term — a second band of
// the same form at the glow multipliers [chosen: §4.12 leaves the term's
// form open]. This is the light the bands add, and `w` is 1 where the
// highlight applies (`d < 0.5`); `add_highlight` lays it over a colour.
fn highlight_light(r: Recipe, d: f32, n: vec2<f32>, cov: f32) -> vec4<f32> {
    let aperture = r.hl_a.w;
    let cs = cos(0.5 * aperture);
    let cs2 = cos(0.5 * aperture * r.hl_bb.z);
    let band_h = HIGHLIGHT_BAND;
    let band_h2 = HIGHLIGHT_BAND * r.hl_bb.y;
    var band = vec2<f32>(0.0);
    // narrow band
    let s = sat(-d / band_h);
    band.x = (1.0 - r.hl_a.x * s) * (1.0 - s) * cov;
    // glow band
    let s2 = sat(-d / band_h2);
    band.y = (1.0 - r.hl_a.x * s2) * (1.0 - s2) * cov;
    let bearings = vec2<f32>(r.hl_b.x, r.hl_b.y);
    let gains = vec2<f32>(r.hl_a.y, r.hl_a.z);
    var c_narrow = vec3<f32>(0.0);
    var c_broad = vec3<f32>(0.0);
    for (var i = 0; i < 2; i += 1) {
        let u = vec2<f32>(sin(bearings[i]), -cos(bearings[i]));
        let q = sat((dot(n, u) - cs) / (1.0 - cs));
        let lobe = q / (1.0 + r.hl_b.z * (1.0 - q));
        let q2 = sat((dot(n, u) - cs2) / (1.0 - cs2));
        let lobe2 = q2 / (1.0 + r.hl_b.z * (1.0 - q2));
        let colour = select(r.hl_second, r.hl_first, i == 0);
        c_narrow += colour.rgb * colour.a * gains[i] * 2.0 * lobe;
        c_broad += colour.rgb * colour.a * gains[i] * r.hl_bb.x * 2.0 * lobe2;
    }
    return vec4<f32>(c_narrow * band.x + c_broad * band.y, select(0.0, 1.0, d < 0.5));
}

// Chroma-preserving cubic soft-light composite for the specular rim
// highlight `light`, keeping HDR highlights (> 1.0) unclamped.
fn add_highlight(outc: vec3<f32>, light: vec4<f32>, k_mul: f32, k_add: f32) -> vec3<f32> {
    let c_soft = clamp(outc, vec3<f32>(0.0), vec3<f32>(1.0));
    let soft = max(
        outc * (1.0 + k_mul * light.rgb * (3.0 - 2.0 * c_soft)) + k_add * light.rgb,
        vec3<f32>(0.0),
    );
    return select(outc, soft, light.w > 0.5);
}

// §4.13: the tint layers — a fill of the shape, then an edge gradient at
// full strength from −1 to 0 pt that eases off to zero 10 pt inward. The
// measured stops (−1, 0, 10 pt) are read as distances measured inward
// [chosen]. The tint's alpha is the effective one (§4.13's
// composite strength is the recipe's, `Tint::declared`), and the gradient's gain follows the luma
// beneath it [chosen: keeps the current form].
// These are the fill's and the gradient's alphas, 0 without a tint or
// coverage; `add_tint` lays them over a colour.
fn tint_alphas(r: Recipe, d: f32, cov: f32) -> vec2<f32> {
    let a_flat = r.tint.a;
    // A flat tint (flag 2, §8.1) takes no edge gradient.
    let edge = step(r.hl_bb.w, 1.5);
    let t = sat(-d / 10.0);
    let a_rim = edge * r.tint.a * (1.0 - ease_cubic(t));
    return select(vec2<f32>(0.0), vec2<f32>(a_flat, a_rim), r.hl_bb.w >= 0.5 && cov > 0.0);
}

// Prominent fill target tint modulated by the underlying body luma `Y_b` (§8.1).
fn prominent_tint_rgb(rgb: vec3<f32>, outc: vec3<f32>, is_light: bool) -> vec3<f32> {
    let y_b = luma(outc);
    let c_prom_light = rgb * (0.60 + 0.40 * y_b);
    let c_prom_dark = mix(rgb, vec3<f32>(1.0), sat(0.12 * (y_b - 0.16)));
    return select(c_prom_dark, c_prom_light, is_light);
}

// The tint `rgb` laid over `outc` at the alphas `a` (`tint_alphas`).
fn add_tint(outc: vec3<f32>, rgb: vec3<f32>, a: vec2<f32>) -> vec3<f32> {
    let c = rgb * a.x + outc * (1.0 - a.x);
    let gain = 0.2 + 0.8 * luma(c);
    return rgb * gain * a.y + c * (1.0 - a.y);
}

// Analytic signed distance (pt) from `p` to sibling element `e` for §8 bleed.
fn bleed_shape_distance(e: ElementShape, p: vec2<f32>) -> f32 {
    let half = e.rect.zw * 0.5;
    let c = e.rect.xy + half;
    let l = p - c;
    var corner = 0u;
    if l.x >= 0.0 && l.y < 0.0 { corner = 1u; }
    if l.x >= 0.0 && l.y >= 0.0 { corner = 2u; }
    if l.x < 0.0 && l.y >= 0.0 { corner = 3u; }
    let r = clamp(e.radii[corner], 0.0, min(half.x, half.y));
    let q = abs(l) - (half - vec2<f32>(r));
    if q.x > 0.0 && q.y > 0.0 {
        let len = length(q);
        if e.params.x > 0.5 && len > 1e-6 && r > 1e-6 {
            let n = uni.misc.z;
            let dir = q / len;
            let reach = r / pow(pow(dir.x, n) + pow(dir.y, n), 1.0 / n);
            return len - reach;
        }
        return len - r;
    }
    return max(q.x, q.y) - r;
}

// Outward unit normal of sibling element `e` at `p`, pointing away from `e`.
fn bleed_shape_gradient(e: ElementShape, p: vec2<f32>) -> vec2<f32> {
    let h = 0.05;
    let gx = bleed_shape_distance(e, p + vec2<f32>(h, 0.0))
        - bleed_shape_distance(e, p - vec2<f32>(h, 0.0));
    let gy = bleed_shape_distance(e, p + vec2<f32>(0.0, h))
        - bleed_shape_distance(e, p - vec2<f32>(0.0, h));
    let g = vec2<f32>(gx, gy);
    if length(g) < 1e-12 {
        return vec2<f32>(0.0, -1.0);
    }
    return normalize(g);
}

// §8: cross-element emissive color bleed from tinted/prominent siblings
// within `BLEED_RADIUS = 36.0 pt`.
fn cross_element_bleed(
    owner: u32,
    p: vec2<f32>,
    d_i: f32,
    n_i: vec2<f32>,
    c_i: vec3<f32>,
    hdr_ceiling: f32,
) -> vec3<f32> {
    let count = min(arrayLength(&recipes), arrayLength(&elements));
    let headroom = max(vec3<f32>(hdr_ceiling) - c_i, vec3<f32>(0.0));
    let edge_decay = exp(min(d_i, 0.0) / 8.0);
    var bleed = vec3<f32>(0.0);
    for (var j = 0u; j < count; j += 1u) {
        if j == owner {
            continue;
        }
        let r_j = recipes[j];
        if r_j.hl_bb.w < 0.5 || r_j.tint.a <= 0.0 {
            continue;
        }
        let elem_j = elements[j];
        let d_j = bleed_shape_distance(elem_j, p);
        if d_j < 0.0 || d_j >= BLEED_RADIUS {
            continue;
        }
        let n_j = bleed_shape_gradient(elem_j, p);
        let w_bleed = exp(-d_j / 12.0) * (1.0 - sat(d_j / BLEED_RADIUS));
        let w_face = 0.35 + 0.65 * edge_decay * max(0.0, -dot(n_i, n_j));
        let is_j_prom = r_j.hl_bb.w > 1.5;
        let is_j_light = r_j.ambient_misc.z > 0.5;
        let e_prom = (select(0.10, 0.06, is_j_light)
            + select(0.25, 0.14, is_j_light) * sat(r_j.hl_b.w)) * r_j.tint.a;
        let e_reg = select(0.22, 0.12, is_j_light) * (r_j.tint.a / 0.4);
        let e_j = select(e_reg, e_prom, is_j_prom);
        bleed += e_j * w_bleed * w_face * (r_j.tint.rgb * headroom);
    }
    return bleed;
}

// ---------------------------------------------------------------- entry ---

@fragment
fn material_fragment(v: FullscreenOut) -> @location(0) vec4<f32> {
    // The pass draws on a region-sized patch: local px + origin = scene px.
    let px = v.position.xy + uni.origin.xy;
    let p = px / uni.scene.z;
    let f = load_field(px);
    let owner = min(f.owner, arrayLength(&recipes) - 1u);
    let r = recipes[owner];
    let fw = max(fwidth(f.d), 1e-4);
    let backdrop = sample_backdrop(p);

    let is_light = r.ambient_misc.z > 0.5;
    let is_clear = r.cast_b.x < 0.2;
    let is_prominent = r.hl_bb.w > 1.5;
    let is_light_regular = is_light && !is_clear && !is_prominent;
    let is_light_prominent = is_light && is_prominent;

    // §4.10: the cast shadow — plain black, no backdrop sample, at the
    // shifted field.
    let f_s = load_field((p - r.cast_a.xy) * uni.scene.z);
    var cast_alpha = 0.0;
    if r.cast_a.w > 0.0 {
        cast_alpha = r.cast_a.w * r.cast_b.x
            * falloff(4.0 * sat(0.25 * f_s.d / r.cast_a.z + 0.5) - 2.0);
    }

    // Past the element's exterior span the pass returns the backdrop
    // (§4.11); the shadow can still cover the pixel.
    if f.d > r.cast_b.y && cast_alpha < 1e-4 {
        return backdrop;
    }

    let n = f.n / max(length(f.n), 1e-4);
    let h_lat = border_lateral(r, n);
    let h_base = select(0.0, 0.28, is_light_regular);
    let ring_black = select(mix(h_base, 0.68, h_lat), mix(0.08, 0.44, h_lat), is_clear);
    let body_d = f.d + 0.40;
    let cov_body = sat(0.5 - body_d / fw);
    let cov_perim = sat(0.5 - (f.d - 0.20) / fw);
    let ring_cov = max(cov_perim - cov_body, 0.0);
    let backdrop_lin = srgb_decode(backdrop.rgb);

    var outc = backdrop;
    if cov_body > 0.0 {
        let own_elem = elements[min(owner, arrayLength(&elements) - 1u)];
        var C = glass_body(r, own_elem.rect.zw, p, body_d, n, cov_body, uni.scene.z);
        // §4.11: hue-preserving channel ceiling, then the display peak.
        let ceiling = min(r.cast_b.z, uni.misc.x);
        let hdr_ceiling = max(ceiling, 1.0);
        C = apply_channel_ceiling(C, ceiling);
        // §4.12: the highlight sibling.
        // §4.13: the tint siblings; a flat tint (§8.1) lies under the
        // highlight, every other tint over it.
        // Each layer is computed once and laid over in either order, as
        // the engine's `backdrop_effect` does.
        let use_light_hl = is_light && !is_clear;
        let k_mul = select(select(0.050, 0.125, use_light_hl), 0.105, is_prominent);
        let k_add = select(select(0.190, 0.000, use_light_hl), 0.038, is_prominent);
        let raw_light = highlight_light(r, body_d, n, cov_body);
        let own_center = own_elem.rect.xy + own_elem.rect.zw * 0.5;
        let touch_pt = select(own_center, r.contour_misc.yz, r.contour_misc.w > 0.5);
        let touch_radius = max(0.5 * own_elem.rect.z, 40.0);
        let u_t = min(length(p - touch_pt) / touch_radius, 1.0);
        let phi = sat(max(r.hl_b.w, 0.0)) * (1.0 - 0.37 * u_t * u_t);
        let press_boost = 1.0 + 0.35 * phi;
        let light = vec4<f32>(raw_light.rgb * press_boost, raw_light.w);
        let tint = tint_alphas(r, body_d, cov_body);
        let fill = select(
            r.tint.rgb,
            prominent_tint_rgb(r.tint.rgb, C, is_light),
            is_prominent,
        );
        let pre = mix(C, fill, select(0.0, tint.x, is_prominent));
        let lit = add_highlight(pre, light, k_mul, k_add);
        C = add_tint(lit, r.tint.rgb, select(tint, vec2<f32>(0.0), is_prominent));
        if phi > 0.0 {
            let c_sat = clamp(C, vec3<f32>(0.0), vec3<f32>(1.0));
            let press_peak = min(max(r.cast_b.z, 1.308), max(uni.misc.x, 1.0));
            let lift_room = max(vec3<f32>(press_peak) - C, vec3<f32>(0.0));
            C = C + phi * 0.22 * lift_room * (0.65 + 0.35 * c_sat);
        }
        C = C + cross_element_bleed(owner, p, body_d, n, C, hdr_ceiling);
        let c_lin = srgb_decode(C);
        if is_light_prominent {
            let a = cov_perim + (1.0 - cov_perim) * cast_alpha;
            let stroke_lin = srgb_decode(fill * (0.90 - 0.08 * h_lat));
            let out_lin = c_lin * cov_body + stroke_lin * ring_cov + backdrop_lin * (1.0 - a);
            outc = vec4<f32>(srgb_encode(out_lin), a + backdrop.a * (1.0 - a));
        } else {
            let a = cov_body + ring_cov * mix(cast_alpha, 1.0, ring_black)
                + (1.0 - cov_perim) * cast_alpha;
            let out_lin = c_lin * cov_body + backdrop_lin * (1.0 - a);
            outc = vec4<f32>(srgb_encode(out_lin), a + backdrop.a * (1.0 - a));
        }
    } else if is_light_prominent && ring_cov > 0.0 {
        let y_b = luma(unpremultiply(backdrop));
        let fill = r.tint.rgb * (0.60 + 0.40 * y_b);
        let stroke_lin = srgb_decode(fill * (0.90 - 0.08 * h_lat));
        let a = cov_perim + (1.0 - cov_perim) * cast_alpha;
        let out_lin = stroke_lin * ring_cov + backdrop_lin * (1.0 - a);
        outc = vec4<f32>(srgb_encode(out_lin), a + backdrop.a * (1.0 - a));
    } else {
        // Outside the inset body: the cast shadow and perimeter border ring
        // darken the backdrop in linear Display P3 and keep its coverage.
        let a = ring_cov * mix(cast_alpha, 1.0, ring_black) + (1.0 - cov_perim) * cast_alpha;
        let out_lin = backdrop_lin * (1.0 - a);
        outc = vec4<f32>(srgb_encode(out_lin), backdrop.a);
    }
    return outc;
}
