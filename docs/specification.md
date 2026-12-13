# Glass material specification

This document specifies the glass material this crate implements: what a glass
element draws, the per-pixel model that produces it, the recipe each element
uses, and the scenes that verify an implementation.

## Conventions

- Lengths are points (pt). The size driver of an element is
  `m = min(width, height)` of its bounds.
- The blur and haze radii (§3, §4.4) set Gaussian deviations in points,
  whatever the element's capture scale. The ambient blur radius (§4.7) is
  in texels of the element's backdrop capture.
- Colours are 8-bit or unit-range encoded **Display P3** (gamut primaries
  `(0.680, 0.320)_R`, `(0.265, 0.690)_G`, `(0.150, 0.060)_B`, D65 white
  point, sRGB transfer curve) unless a section says linear. Encoded-space
  luma weights in the Display P3 working space are
  `Y = 0.22897·R + 0.69174·G + 0.07929·B` [fitted].
- `sat(x)` clamps to [0, 1]. `mix(a, b, t) = a + (b − a)·t`.
- The field `d` is the signed distance to the element's silhouette, negative
  inside. `n` is its unit outward normal.

Every value and every form carries one of these tags:

| Tag | Meaning |
|---|---|
| **measured** | A value observed from the target appearance. |
| **fitted** | A law or form fitted to observations. A fitted size law reproduces every observed size exactly and is not claimed outside the observed range; a fitted form, with the rest of the model, reproduces the pixels of §6 within the 2-level difference between the two observed displays. |
| **chosen** | A starting value or form we picked. It is a property of this specification, not an observation, and is the first thing to revise when an observation contradicts it. |

Where the observations do not determine a value, the specification says so as
an open question. An implementation that needs a value there states its own
choice and tags it **chosen**.

## 1. Families and settings

A glass element belongs to one of two **families**:

- **Regular**: a frosted surface that hides detail behind it and changes with
  the appearance.
- **Clear**: a nearly transparent lens that keeps the content behind it
  legible and is identical in both appearances.

Two settings outside the element select the recipe:

- **Appearance**, dark or light. It changes the regular family only (§5.3).
- **Translucency**, a user setting from 0 to 1, default 0.5. It changes both
  families (§5.4). It is chosen by the user and does not follow the
  content behind the glass.

A recipe never depends on the backdrop's content [fitted: one recipe per
element reproduces the §6 interiors over black, grey and white]. The rendered
pixels follow the backdrop because the operations below read it.

## 2. Structure of an element

An element draws, bottom to top:

1. **The cast shadow**, outside its silhouette (§4.10).
2. **The glass body**: the backdrop behind the element, captured once,
   downsampled to the element's capture scale and resampled with refraction,
   depth-dependent blur, haze, grading, ambient pickup, contour shade and
   border correction (§4.1–§4.11). Only pixels inside the silhouette, with
   antialiased coverage, are drawn.
3. **The highlight layer**: a two-light rim highlight (§4.12).
4. **The tint layers**, on tinted elements only (§4.13).
5. **Content**, with the foreground dispersion of §4.14.

The material composites over the backdrop in encoded sRGB space [fitted: the
cast shadow's measured fringe matches an encoded-space blend and not a linear
one, §6].

### Shape field and groups

The field `d` of a standalone element is the signed distance of its shape: a
rounded rectangle with continuous or circular corners, a capsule or a circle.
The **ellipse bend**, which bends the normal in the corners toward the
inscribed ellipse's, is 0.5 on the large rounded card and on the capsule of element 3
(§7), and 0 on every other verification element [measured]; its dependence on
shape is open.

Elements in a **container** share one backdrop capture and one field: translucent
glass members join smoothly over a smoothing distance of 30 pt, while
prominent flat-tinted members keep hard-minimum geometric separation (`k = 0`)
and couple light across gaps up to `R_bleed = 36 pt` (`λ_bleed = 12 pt`,
emissive strength scaled by emitter press progress). A standalone element's
smoothing is 8 pt. All members render with one recipe, the container recipe of
§5.6 [measured]. Inside the union, each pixel takes the tint and the ellipse
bend of the member whose own field is smallest there [chosen]. Gaps of 16 pt
between translucent container members stay open at rest, and translucent members
brought together merge into one continuous shape [measured], while independent
prominent and translucent controls stay cleanly separate down to narrow gaps.

## 3. Lobe profile and blur level

Four operations displace a backdrop sample along the normal by a
quarter-circle lobe [chosen]:

```
lobe(d, depth, shift) = shift · (1 − sqrt(t·(2 − t))),   t = sat(−d / depth)
```

The displacement is the full `shift` at the silhouette, where the profile has
a vertical tangent, and falls to 0 with zero slope at `depth` inside it. A
negative shift pulls the sample inward, which magnifies.

A blur radius `b` blurs the capture by a Gaussian of standard deviation
`σ = 5/3·b` pt [fitted: the clear card at `b` = 0, 0.375 and 0.75 over the
grid and the grid over the split, §6, where a capture texel is 2/3 pt and
`σ` is `2.5·b` texels]. The deviation is a length on the backdrop: the
capture scale sets only the resolution at which the capture realizes it
[fitted: the black | white edge through the large card, captured at 0.25,
§6]. Every observation was made at 3 px/pt, so whether the deviation
follows points or device pixels is open; this specification takes points
[chosen]. The law is fitted for `b ≤ 0.75`; the regular family's radii
reach 5, and this specification extends the law to them [chosen]. Reading
the capture's mip chain at the level of `b` capture texels instead keeps up
to 2.3 times the measured contrast at `b = 0.75` (§6).

The ambient sample (§4.7) reads the capture under a Gaussian of
`σ = sqrt(x²/4 − 1/12)` capture texels, `x = b < 2 ? 1 + b/2 : b` for a
radius of `b` capture texels (at least 1) [chosen]; it is the deviation a
read of a 2 × 2-mean chain at level `log2 x` makes, `(x² − 1)/12` from the
reductions and `x²/6` from the bilinear read:

```
σ(b) = sqrt(x²/4 − 1/12)
```

Two shadow terms weight by a smooth step `falloff(x)` that runs from 1 at
`x = −2` to 0 at `x = 2` [fitted: the cast shadow fringe of §6]:

```
falloff(x) = 0.5 + x·(−0.5605 + x²·(0.16821 + x²·(−0.034454 + x²·0.0029545)))
```

## 4. The per-pixel model

The operations below run in this order for each pixel of an element. `p` is
the pixel, `C` the working colour (encoded, unpremultiplied).

### 4.1 Capture

The backdrop under the element's bounds plus the reach of its samples is
captured at the element's **capture scale** and mip-mapped. A capture texel
is the mean of the device pixels it covers [fitted: at blur radius 0 the
model reproduces the clear card's interior over the grid over the split
within 0.3 levels, §6]. The capture reads the backdrop through a chain of
reductions that weight each texel under a texel of the next level equally,
so a texel weights the pixels under it near equally even where a level does
not halve the one below it evenly [chosen]; the 2 × 2 mean and the
`[1, 5, 10, 10, 5, 1]/32` kernel both satisfy it, each source texel's
weights summing to 16/32 in either parity. A capture whose
texels weight some pixels of a periodic backdrop more than others shifts
the backdrop's mean by an amount that drifts across the capture; over the
grid the large regular card showed that drift as a 2-level bowl (§6). All
samples below read this capture at a displaced
point, blurred by a radius or at a level (§3). A container is captured once,
under the union of its members' bounds, at the capture scale of its recipe
(§5.6).

### 4.2 Refraction

Inside the silhouette, the **primary sample** is taken at
`p + n·lobe(d, primary depth, primary shift)`. When the **rim mix** is
positive, a **rim sample** is taken at `p + n·lobe(d, rim depth, rim shift)`
and mixed in:

```
C = mix(primary, rim, rim mix · sat((d − r0) / (r1 − r0)))
```

with the **rim ramp** `(r0, r1)`. Refraction happens only inside the
silhouette; the rim sample is a second view from inside, not a bend of the
content around the element [chosen]. The ramp is `(−1, 0)` pt on regular
surfaces and `(−1.5, 0)` pt on active clear lenses (`rim mix = 0.55`, pulling
adjacent backdrop or track hue onto the outer 1.5 pt lip). On clear lenses
within `x = −d < min(0.18·m, 8.0)` pt of grazing edges, the primary sample
integrates 7 spectral taps displaced by `±2.5·meniscus(−d, min(0.18·m, 8.0))`
pt along `n`.

The displacement profile through the clear card has not been observed: grid
lines through it are lost at its top edge, and a mid-card line is shifted by
about −0.17 pt [measured]. The lobe's shape against an observed displacement
is open.

### 4.3 Depth-dependent blur

The primary and rim samples are blurred (§3) by the radius
`blur radius · g(d')`, where `d' = d + lobe(…)` is the sample's refracted
depth and `g` interpolates the **blur gains** `g0…g3` linearly between the
**blur depths** `d0…d3`, keeping `g0` below `d0` and `g3` above `d3`; equal
consecutive depths make a step [chosen].

### 4.4 Haze

The primary sample is joined by the **haze** `F`, a blurred estimate of the
backdrop: the capture at the pixel, blurred by a Gaussian of standard
deviation `2·r` pt for the **haze radius** `r`, and unpremultiplied
[fitted: the black | white edge through the 60 pt circle and the
160 × 80 pt capsule, captured at 0.5, and through the large card and the
circle in its container, captured at 0.25, §6]. Like the §3 deviation it
does not follow the capture scale. A deviation of `r` capture texels is
5.3 pt on the circle and 10.7 pt on the card: the circle's dark side then
stays within 4 levels of black until 10 pt from the edge, where the
device's has risen from 38 at 28 pt to 64. The haze is not read at the
level of its radius either: the 2 × 2 means at level 3 alias the grid's
24 px period into a 32 pt ripple through the large card (§6). Then
[chosen]:

```
C1 = a · min(C, F) + b · max(C, F) + (1 − a − b) · C
C  = mix(C1, F, haze mix)
```

with the **min weight** `a`, the **max weight** `b` and the **haze mix**. This
runs before the rim-sample mix of §4.2.

### 4.5 Luminance limit

Before the grade, a bright sample is pulled down [fitted: with the ambient
gate of §4.7 the model reproduces every measured interior of the large cards,
§6]:

```
Y   = 0.2126·C.r + 0.7153·C.g + 0.0722·C.b
a   = sat(1 − Y·(1 − L))
C'  = mix(vec3(a·Y), a·C, 1 + (1 − a)·0.3)
```

where `L` is the **luminance limit**. At `L = 1` the step is the identity.
Whether the limit differs on SDR output is open: for the light appearance
0.94 is a candidate value there, and this specification uses 1.

### 4.6 Grade

The **grade** acts on the encoded, unpremultiplied colour [fitted: the
interiors of §6]. It maps luma onto [**floor**, **ceiling**] and scales
chroma by **chroma**:

```
Y' = (ceiling − floor)·Y + floor                // luma remap
c' = chroma · (c − 0.5) + 0.5                   // Cb, Cr centred at 0.5
graded = YCbCr⁻¹(Y', c')
C = mix(C, (1 − wash.a)·graded + wash.a·wash.rgb, grade mix)
```

with the BT.709 YCbCr transform (`Y = 0.2126 R + 0.7152 G + 0.0722 B`,
`Cb = (B − Y)/1.8556 + 0.5`, `Cr = (R − Y)/1.5748 + 0.5`). The **wash**, a
colour with an alpha, is composited over the graded colour by that alpha.

### 4.7 Ambient pickup

A third sample, the **ambient sample**, is pushed outward by
`lobe(d, ambient depth, ambient shift)`, blurred at the deviation of its own
**ambient blur** radius (§3), graded by the **ambient grade** (same construction as
§4.6, no wash) and mixed in, so the surroundings' colour reaches the interior:

```
Yg = 0.2125·C.r + 0.7153·C.g + 0.0721·C.b
k  = favours light ? Yg : 1 − Yg
w  = ambient strength · (sat((d − e0)/(e1 − e0)) · k²)²
C  = mix(C, ambient, w)             // the ambient colour is not clamped
```

with the **ambient ramp** `(e0, e1) = (1, 0)` [measured], which is 1 through
the whole interior. The **ambient gate** has two polarities: `k = 1 − Yg`
weights the pickup toward dark pixels, `k = Yg` (favours light) toward bright
ones. The squared, linear-in-luma gate and its two polarities are fitted:
together with §4.5 they reproduce every measured interior of the large cards
(§6).

### 4.8 Contour shade

A soft band along the silhouette, moved down by the **contour shade shift**,
darkens the glass body [chosen]:

```
S(q) = falloff(4·sat(0.17676·q + 0.5) − 2)
αR   = density · wR · sat(S(dR / s) − S((dR + width) / s)) · mix(1, coverage, clip)
result = αR·black + (1 − αR)·result
```

`dR` is the field of the shape moved by the shift and `wR` the shape weight of
that evaluation (1 for a standalone element), `density` the **contour shade
density**, `s` its **softness** and `width` its band **width**. The band lies
just inside the moved contour. With **clip** 1 it is limited to the glass
coverage, so it darkens a band along the sides and a few points below the top
edge, and the part of the moved contour below the element is not drawn. The
shift's direction is open; this specification takes it downward, like the
cast shadow's [chosen]. At density 0.06 the band is at most 2 levels deep: on the
large card over black, the rim 8 pt inside the top edge reads 31 against 32
in dark appearance and 134 against 136 in light [measured], which cannot be
separated from the rim's own falloff.

### 4.9 Border correction

A perimeter border ring darkens the silhouette's outer annulus around `d = 0`
(`ring_cov = max(cov_perim − cov_body, 0)` where the glass body is inset by
`0.40` pt, `body_d = d + 0.40` pt, and the outer perimeter extends to
`d = +0.20` pt), leaving interior glass pixels (`body_d ≤ −0.5 / scale`) free
of border darkening [measured].

- **Clean interior.** Measured `2×` lateral-cap profiles show no interior
  darkening inside the inset glass body: regular light reads
  `(135, 223, 165)` / `(129, 185, 255)` against interior `(136, 223, 166)` /
  `(129, 186, 255)`, regular dark reads `(81, 169, 103)` / `(63, 123, 255)`
  against `(81, 169, 103)` / `(63, 124, 255)`, dark prominent reads
  `(70, 149, 243)` / `(68, 148, 244)` against `(70, 149, 244)` /
  `(68, 148, 244)`, and the light tab bar reads `(250, 250, 250)` against
  `(249, 249, 249)` [measured].
- **Lateral opposing lobes.** Two opposing directional lobes (`bearing = π/2`,
  `strength = 0.4`, `aperture = 75°` in dark and clear recipes, `106°` in light
  SDR; each lobe is a saturated directional ramp `q` shaped as
  `q / max(1 + strength·(1 − q), ε)` summed into `h_lat`) produce dark lateral
  perimeter lobes (`0.68` linear black alpha on `ring_cov`) across regular
  light, regular dark, and dark prominent elements [measured].
- **Light-appearance `360°` dark hairline base.** In light regular glass, an
  omnidirectional dark hairline runs around the full perimeter with base weight
  `h_base = 0.28` linear black alpha combined via `mix(h_base, 0.68, h_lat)`;
  dark appearance carries `h_base = 0`, and clear glass carries
  `ring_black = mix(0.08, 0.44, h_lat)` [measured].
- **Inset glass body.** Evaluating `glass_body`, `highlight_light`, and
  `tint_alphas` on `body_d = d + 0.40` pt with `cov_body = sat(0.5 − body_sdf / fw)`
  keeps bright glass wash off the perimeter annulus so the `0.5` pt rim stays
  crisp over white and saturated colour backdrops alike, while
  `cov_perim = sat(0.5 − (geom_sdf − 0.20·u) / fw)` vanishes `1` px outside the
  element [fitted].

### 4.10 Cast shadow

Outside the silhouette the element casts a plain black shadow, independent of
the backdrop, whose weight falls off from the shape moved by the **cast
shift** [fitted: `α` reproduces every measured fringe sample above and below
the large card, §6]:

```
d2 = field of the shape translated by the cast shift
α  = w2 · cast density · cast gain · falloff(4·sat(0.25·d2 / cast falloff + 0.5) − 2)
```

`w2` is the shape weight of the shifted evaluation (1 for a standalone
element), the **cast density** a size-dependent factor, the **cast gain** a
per-family factor and the **cast falloff** the length over which the weight
falls off. Without the gain the model
gives 154 at 1 pt below the large card on white in dark appearance, against
the measured 225.

The clear family casts a subtle downward shadow (`cast_shift = (0, 4)` pt,
`cast_falloff = 6.0` pt, `cast_density = 0.8`, `cast_gain = 0.1`, ~8 % peak
darkening) [measured].

### 4.11 Output

Inside `cov_body > 0` (`body_d = d + 0.40` pt), the glass body, highlight, and
tint layers accumulate a straight (unpremultiplied) colour `C` that is
premultiplied by `cov_body` once at final compositing [fitted]. Across the
perimeter annulus `ring_cov = max(cov_perim − cov_body, 0)`, the §4.9 perimeter
border ring (or the light prominent darkened-tint stroke of §4.13 when active)
composites alongside the §4.10 cast shadow, with total alpha
`cov_body + ring_cov · mix(cast_alpha, 1, ring_black) + (1 − cov_perim) · cast_alpha`
(or `cov_perim + (1 − cov_perim) · cast_alpha` for light prominent) [fitted]. Each
body colour is limited by a hue-preserving **channel ceiling** (scaling all
channels uniformly by `limit / max(R, G, B)` whenever the peak exceeds the
ceiling so saturated Display P3 primaries preserve chromaticity), then by the
**display peak**, the largest encoded value the target holds: 1.0 on an SDR
target, 1.2 on the observed HDR display [measured]. Specular rim highlights,
touch-point press glow, and cross-element emissive bleed preserve HDR headroom
past 1.0 up to the target's peak. On an SDR target both limits sit above the
1.0 the target holds.

Each element has an **exterior span** (§5): the distance outside the
silhouette over which the element's field is evaluated.

### 4.12 Highlight layer

Above the glass body, a separate layer adds a white rim highlight from two
lights, a **first** and a **second**:

- **Bearings.** The bearing θ points a light along `(sin θ, −cos θ)` in a
  y-down space: 0 lights the top edge, π the bottom edge. The first light is
  at 0 and the second at π [fitted: the rim on the large card is equally strong on its
  top and bottom edges, §7 Rim].
- **Gains** 0.5 and 0.5, **inner fade** 0.75 (the share of a band's weight
  lost by its inner edge), **colours** white at alpha 1 [measured].
- **Aperture** π/2 on the large card (m = 200.33) and 4π/9 on every other
  verification element [measured]. The rule between them is open.
- **Glow.** A second, broader band whose gain, width and aperture
  multipliers are 0.15, 8 and 0.65 [measured]. Its form is open.
- The layer acts on the colour already accumulated under it, within the
  highlight's coverage [chosen]. The narrow rim band spans `1.5` pt inward
  (with the `8×` glow band spanning `12.0` pt) and composites onto the glass
  body `C` via the chroma-preserving soft-light law
  `C · (1 + k_mul · L · (3 − 2 · sat(C))) + k_add · L` with
  `(k_mul, k_add) = (0.050, 0.190)` for regular dark glass and
  appearance-independent clear lenses, `(0.125, 0.000)`
  for regular light glass, and `(0.105, 0.038)` for prominent tinted glass
  [fitted: reproduces top and bottom rim profiles over black dark
  `(85 → 62 → 42 → 38)` at `d = −0.25, −0.75, −1.25, −2.25` pt and over
  saturated blue `(55, 109, 234)` in dark and light appearances within `6.9`
  and `4.5` levels RMSE respectively].
- **Inset rim alignment.** Because the glass body and highlight evaluate on the
  inset distance `body_d = d + 0.40` pt (§4.9), the narrow specular band peaks
  `0.5–0.75` pt inside the nominal `d = 0` edge without bleeding onto the
  perimeter border annulus [fitted].
- Whether the highlights respond to device motion is open: no observation was
  made with the device tilted.

### 4.13 Tint layers

A tinted element adds two layers over the highlight: a fill of the shape in the
tint colour, and an edge gradient of the tint colour at full alpha from −1 to
0 pt, falling to alpha 0 at 10 pt [measured stops].

- **Straight-colour coverage.** Inside `cov > 0`, the accumulated material
  colour `C` is straight before final premultiplication by `cov` (§4.11); the
  flat and rim tint alphas (`a_flat`, `a_rim`) are gated on `cov > 0` without
  multiplying by `cov` a second time, because a duplicate `cov` factor yields
  `cov²` edge blending that washes prominent anti-aliased boundaries to
  `(229, 235, 245)` over white [fitted].
- **Light prominent perimeter stroke.** In light appearance, prominent tinted
  elements fill the §4.9 perimeter annulus `ring_cov` with the darkened tint
  `fill · (0.90 − 0.08 · h_lat)` weighted by `ring_cov` [fitted].

The strength with which the flat and edge tint layers composite on non-prominent
elements, relative to the tint's declared opacity, is open.

### 4.14 Foreground dispersion

Content inside the glass is refracted by its own lobe and split into a
spectral fringe of seven taps along a dispersion axis, with an edge opacity
fade [chosen]. Its parameters are open. Whether the glass body's primary
sample takes a similar spectral path is open.

## 5. Recipes

Values are for translucency 0.5, the default. §5.4 gives the dependence on the
setting.

### 5.1 Regular family

| Parameter | Law or value | Tag |
|---|---|---|
| capture scale | 0.5 for 34.33 ≤ m ≤ 80; 0.25 at m = 200.33. Between 80 and 200.33 open. | measured |
| blur radius | 5 | measured |
| blur depths | −0.5·m, −1, 0, 0 | fitted (0) / measured |
| blur gain 0 | 0 at m ≤ 60; 0.133 at m = 80; 0.8 at m = 200.33. `0.8·sat((m − 56)/144)` passes through the last two points; it is one of many such curves, and every value between the measured sizes is open. | measured |
| blur gain 1 | half of blur gain 0 | fitted |
| blur gains 2, 3 | 0.5, 1 | measured |
| primary shift | −min(0.5·m, 60) | fitted |
| primary depth | min(0.25·m, 20) | fitted |
| rim shift | max(16, 0.25·m) | fitted |
| rim depth | max(16, 0.2·m) | fitted |
| rim ramp, rim mix | (−1, 0), 0.6 | measured |
| grade and wash | §5.3 | measured |
| grade mix | 1 | measured |
| luminance limit, dark | 0.6 at m ≤ 60, 0.5 at m = 80, 0.35 at m = 200.33. Between them open. | measured |
| luminance limit, light | 0.825 at m ≤ 60 (controls over chromatic backdrops); 1.0 on large cards (`m = 200.33`). Between them open. | fitted |
| ambient shift, ambient depth | 0.35·m | fitted |
| ambient blur | 0 at m ≤ 60; 0.35·m at m = 80 and m = 200.33. Between 60 and 80 open. | measured / fitted |
| ambient strength | 0 at m ≤ 60; dark 0.133 at m = 80 and 0.8 at m = 200.33; light 0.083 and 0.5. These are `0.8·sat((m − 56)/144)` and `0.5·sat((m − 56)/144)` at those points, with the same caveat as blur gain 0. | measured |
| ambient ramp | (1, 0) | measured |
| ambient grade | §5.3 | measured |
| haze radius | 8 | measured |
| haze min weight, max weight | §5.3 | measured |
| haze mix | 0.5 | measured |
| contour shade density, shift, softness, width, clip | 0.06, 8, 5, 4, 1 | measured |
| border strength, bearing, band width, band offset, colour bias | 0.4, π/2, 0.533, +0.25, −0.3 (exterior peak, §4.9) | fitted |
| border aperture | §5.3 | measured |
| cast shift | (0, 8) | measured |
| cast falloff | 4 at m ≤ 60, 7.33 at m = 80, 24 at m = 200.33. Between them open. | measured |
| cast density, dark | 0.04 at m ≤ 60, 0.133 at m = 80, 0.6 at m = 200.33. Between them open. | measured |
| cast density, light | 0.04 at m ≤ 60, 0.1 at m = 80, 0.4 at m = 200.33. Between them open. | measured |
| cast gain | 0.3 | fitted (§4.10) |
| channel ceiling | §5.3 | measured |
| exterior span | 8.89 at m ≤ 60; 9.11 dark, 8.89 light at m = 80; 39.83 dark, 37.90 light at m = 200.33. Between them open. | measured |
| highlight aperture | 4π/9 at m ≤ 80, π/2 at m = 200.33. Between them open. | measured |

The fitted laws hold over the measured range 34.33 ≤ m ≤ 200.33. Behaviour
above m = 200.33 is open; in particular no cap of the rim lobe has been
observed.

### 5.2 Clear family

| Parameter | Law or value | Tag |
|---|---|---|
| capture scale | 0.5 | measured |
| blur radius | 0.75 | measured |
| blur depths | −0.5·m, −1, 0, 0 | fitted / measured |
| blur gains | 0.25, 0.25, 0.5, 1 | measured |
| primary shift | −0.65·m | fitted |
| primary depth | min(0.36·m, 20) | fitted |
| rim shift, depth | 0.2·m, 0.125·m | fitted |
| rim ramp, rim mix | (−1.5, 0), 0.55 | measured |
| grade floor, ceiling, chroma | 0.04, 1.04, 1.06 | measured |
| wash | white at alpha 0 | measured |
| luminance limit | 1 | measured |
| ambient pickup | off: shift, depth, blur and strength 0 | measured |
| ambient grade floor, ceiling, chroma; gate | 0.75, 1, 1.2; favours light (inert while the pickup is off) | measured |
| haze | off: radius and weights 0 | measured |
| contour shade | off | measured |
| cast shadow | shift (0, 4) pt, falloff 6.0 pt, density 0.8 | measured |
| cast gain | 0.1 | measured |
| border | as the regular family, aperture 75° | measured |
| channel ceiling | 1.192 | measured |
| exterior span | 1.533 | measured |
| highlight aperture | 4π/9 | measured |

The fitted laws hold over 40 ≤ m ≤ 80. Behaviour above m = 80 is open.

### 5.3 Appearance

The regular family switches these values with the appearance; the clear family
switches none [measured]:

| Parameter | Dark | Light |
|---|---|---|
| grade floor, ceiling, chroma (`m ≤ 60` controls, `s = 0.5`) | 0.125, 1.160, 1.25 [fitted] | 0.350, 1.100, 1.45 [fitted] |
| grade floor, ceiling, chroma (`m = 200.33` large card) | 0.125, 1.125, 1.3 | 0.4, 1.03, 1.2 |
| wash (`s = 0.5`) | black at alpha 0.02 (`m ≤ 60`) / 0 (`m = 200.33`) | white at alpha 0.25 (`m ≤ 60`) / 0.20 (`m = 200.33`) |
| luminance limit | by size (§5.1) | 0.825 (`m ≤ 60`) / 1 (`m = 200.33`) |
| ambient grade floor, ceiling, chroma | 0.125, 0.5, 1 | 0.9, 1, 1.2 |
| ambient gate | `1 − Yg` | `Yg` (favours light) |
| haze min weight, max weight (`s = 0.5`) | 0.58 (`m ≤ 60`) / 0.9 (`m = 200.33`), 0 | 0, 0.66 (`m ≤ 60`) / 0.9 (`m = 200.33`) |
| haze mix (`s = 0.5`) | 0.08 (`m ≤ 60`) / 0.5 (`m = 200.33`) | 0.19 (`m ≤ 60`) / 0.5 (`m = 200.33`) |
| channel ceiling | 1.308 | 1.070 |
| border aperture | 75° | 96° (106° on SDR output) |
| ambient strength, cast density, exterior span | by size (§5.1) | by size (§5.1) |

The `m ≤ 60` control rows reproduce all measured interiors over black, white,
saturated green `(81, 166, 104)` and saturated blue `(55, 109, 234)` within
`3.9` levels in light appearance (`131`, `249`, `(141, 227, 165)`,
`(133, 189, 255)` against measured `132`, `249`, `(136, 223, 174)`,
`(130, 189, 255)`) and within `1.7` levels in dark appearance (`31`, `186`,
`(81, 168, 105)`, `(66, 124, 255)` against measured `31`, `184`,
`(81, 168, 108)`, `(64, 126, 253)`) [fitted]. Over black in dark appearance,
the top and bottom rim highlight of a `34.5` pt regular control lifts the
outer `1.5` pt rim band to `(85, 85, 85)` at `d = −0.25` pt, `(62, 62, 62)`
at `d = −0.75` pt, and `(42, 42, 42)` at `d = −1.25` pt over the `(32, 32, 32)`
body [measured].

Highlight bearings and colours do not switch.

### 5.4 Translucency setting

Values at the setting `s ∈ [0, 1]`. Rows marked *linear* interpolate linearly
between their values at 0, 0.5 and 1; observations at 0.25 and 0.75 lie on
those lines [measured]. Rows not marked *linear* were observed at 0, 0.5 and
1 only, and their values between those points are open.

| Parameter | s = 0 | s = 0.5 | s = 1 | |
|---|---|---|---|---|
| regular wash, dark | grey 0.125 at alpha 0 | black at alpha 0 | grey 0.125 at alpha 0.5 | linear (alpha) |
| regular wash, light | white at alpha 0 | white at alpha 0.2 | white at alpha 0.5 | linear |
| regular capture scale, m = 200.33 | 0.333 | 0.25 | 0.125 | |
| regular capture scale, m ≤ 80 | 0.5 | 0.5 | 0.125 | |
| regular haze min weight (dark), max weight (light) | 0.675 | 0.9 | 0.9 | linear |
| regular haze mix | 0 | 0.5 | 1 | linear |
| regular luminance limit, dark, m = 200.33 | 0.45 | 0.35 | 0.35 | linear |
| regular luminance limit, dark, m = 80 | 0.54 | 0.5 | 0.5 | linear |
| regular luminance limit, dark, m ≤ 60 | 0.6 | 0.6 | 0.6 | |
| clear blur radius | 0 | 0.75 | 0.75 | linear |
| clear blur gains | 0, 0, 0, 0 | 1, 0.5, 0.5, 1 | 1, 0.5, 0.5, 1 | |
| clear haze radius, mix | 0, 0 | 0, 0 | 8, 1 | linear (mix) |

Grade floor, ceiling and chroma, and the clear family's wash, do not move with
the setting.

### 5.5 Tinted and interactive elements

A tint adds the layers of §4.13. Element 3, the only tinted and the only
m = 80 regular element, matches every fitted law at its size; whether its tint
or its interactivity contributes to its size-specific values (cast falloff
and density, luminance limit, exterior span) is open.
Interaction does not change the recipe [measured].

The interactive material (the `.interactive()` behaviour) never changes its
geometry on press or drag: a 200 × 80 pt tinted element, a
200 × 80 pt untinted element, a 66 × 34 pt element and a plain-style button all
kept a growth of 1.000 through a press and through a drag [measured]. Any press
feedback of the material that is not geometry is unchanged.

Growth belongs to the button control, not to the material: §8.1 specifies it.
The grown button keeps its idle recipe [measured].

### 5.6 Containers

The members of a container render with one recipe, the **container recipe**,
built from the recipes they would have standing alone. *Largest* and
*smallest* are the members with the largest and the smallest `m`:

| Parameter | Value | Tag |
|---|---|---|
| capture scale | the largest member's | measured |
| primary shift, primary depth, blur depth 0 | the smallest member's | measured |
| every other value of §5.1 | the largest member's | measured |

Because the capture scale never grows with `m`, the container's capture scale
is the smallest among its members' recipes. The members' order does not
matter, and the container's own bounds are not a size driver [measured].

Observed on device (dark appearance, translucency 0.5), as interior means of
the centre half of each member's frame. Each 60 pt circle is measured
standing alone and as a member of the container named in its row:

| Circle's container | Backdrop | Circle alone | Circle in container | Largest member, alone / in container |
|---|---|---|---|---|
| with a 300 × 200.33 pt card (radius 40), 40 pt below it | white | 186.3 | 122.5 | 122.7 / 122.7 |
| | grey 0.5 | 134.7 | 116.6 | 117.1 / 117.1 |
| | black | 31.5 | 31.5 | 31.5 / 31.5 |
| with a 160 × 80 pt capsule, 50 pt beside it | white | 186.4 | 160.4 | 160.5 / 160.5 |
| | grey 0.5 | 134.8 | 127.5 | 127.7 / 127.7 |
| with a second 60 pt circle, the two spanning 200 × 200 pt | white | 186.4 | 186.4 | — |

Over a vertical black | white edge through the circle's centre, the circle
beside the card steps from 84 to 136 within 2 pt when it stands alone; in the
container its interior ramps over about 13 pt, as the card's does, and it
casts the card's shadow. The card and the capsule render the same in their
containers as alone, to within 1 level. The container with the card captures
at 0.25 and the circle alone at 0.5; the containers with the capsule or a
second circle capture at 0.5. In both mixed containers the primary shift and
depth are −30 and 15, the circle's, where the card alone has −60 and 20 and
the capsule −40 and 20; listing the circle first or last changes nothing.

In both mixed containers the member with the largest `m` is also the largest
by area, so whether the larger member is chosen by `m` or by area is open.
Only regular containers were observed: a clear container, one mixing the two
families, or one with tinted and untinted members has not been, and which tint
each member draws is chosen (§2).

## 6. Model checks

The model above, with the §5 recipes, against measured pixels. Shadow
samples lie on the vertical centre line of the large card; interiors are the
mean of the centre half of an element's frame (§7 layout).

**Cast shadow around the large card** (§4.10; encoded-space blend over the
backdrop, cast gain 0.3, cast falloff 24):

| Sample | Model, dark / light, white | Measured | Model, dark / light, grey | Measured |
|---|---|---|---|---|
| 1 pt below | 225 / 235 | 225 / 235 | 113 / 118 | 113 / 118 |
| 8 pt below | 232 / 240 | 232 / 240 | | |
| 20 pt below | 244 / 248 | 244 / 248 | 122 / 124 | 122 / 124 |
| 1 pt above the top | 241 / 246 | 241 / 246 | | |

A linear-space blend of the same weight would give 241 at 1 pt below on dark
white, against the measured 225.

**Interior** (§4.5–§4.7 on a uniform backdrop, where every sample equals the
backdrop):

| Element, backdrop | Model | Measured |
|---|---|---|
| regular #1 dark, black | 32 | 32 |
| regular #1 dark, grey | 116 | 116 / 115 |
| regular #1 dark, white | 122 | 122 |
| regular #1 dark, white, translucency 0 | 146 | 146 |
| regular #1 dark, white, translucency 1 | 86 | 86 |
| regular #1 light, black | 136 | 136 |
| regular #1 light, grey | 205 | 203 / 205 |
| regular #1 light, white | 255 (clamped) | 254 / 255 |
| clear #2, black | 32 | 32 |
| clear #2, grey | 154 | 154 |
| clear #2, white | 255 (clamped) | 255 |

Values `a / b` are the two observed displays.

**Blur through the clear card** (§3, §4.1, §4.3; the model applied to the
captured bare backdrop, rows of the card's interior where refraction does
not reach, `x` from 20 pt inside either end): the luma standard deviation
along a row, at translucency 0, 0.25 and 0.5 (blur radius 0, 0.375, 0.75).

| Backdrop, row | Radius | Model | Measured | Level read (§3) |
|---|---|---|---|---|
| grid over the split, centre row | 0 | 18.69 | 18.72 | 18.69 |
| grid over the split, centre row | 0.375 | 11.80 | 12.28 | 16.52 |
| grid over the split, 2.7 pt below centre | 0.375 | 13.14 | 12.87 | 16.93 |
| grid over the split, centre row | 0.75 | 8.49 | 8.65 | 14.82 |
| grid over the split, 2.7 pt below centre | 0.75 | 9.84 | 9.77 | 15.59 |
| grid, 1 pt below a line (the centre row) | 0.75 | 12.42 | 12.06 | 23.51 |
| grid, midway between lines | 0.75 | 8.19 | 8.54 | 19.68 |

The last column reads the capture's mip chain at `level(b)` instead; at
radius 0.75 it keeps 1.7 to 2.3 times the measured contrast.

**Large regular card over the grid** (§4.1, §4.4; dark and light appearance,
translucency 0.5): the luma standard deviation along the card's centre row,
`x` from 20 pt inside either end. The grid is not visible through the card,
and the observed card is flat.

| Appearance | Model | Measured |
|---|---|---|
| dark | 0.00 | 0.00 |
| light | 0.00 | 0.00 |

A capture texel that weights the device pixels under it unequally (§4.1)
gives 0.63 dark and 0.90 light, a bowl across the whole card; a haze read
at the level of its radius (§4.4) leaves a 32 pt ripple of 0.26 dark and
0.48 light.

**Black | white edge through the elements** (§3, §4.4; §7 scenes 4 and 5
over the edge, dark appearance, translucency 0.5): the luma of the 4 pt
band around each element's centre row, across 28 pt either side of the edge
(90 pt for the card), against the device capture of the same elements.
The 60 pt circle standing alone, every 2 pt from 28 pt left of the edge:

| | Profile |
|---|---|
| Model | 38 39 41 43 47 51 54 58 61 66 71 76 80 85 · 135 144 150 155 160 165 168 170 173 175 176 177 178 178 |
| Measured | 38 39 40 43 46 48 52 54 59 64 69 75 80 84 · 136 146 154 160 164 168 171 174 176 178 179 180 180 180 |
| Deviations in capture texels | 31 31 31 31 32 32 32 32 33 35 41 49 61 76 · 136 157 170 177 181 184 184 184 184 184 183 182 182 181 |

The mean absolute difference from the measured profile, in levels:

| Element | Capture scale | Model | Deviations in capture texels |
|---|---|---|---|
| 60 pt circle, alone | 0.5 | 2.3 | 13.1 |
| 160 × 80 pt capsule, alone | 0.5 | 1.7 | 10.6 |
| 60 pt circle, in the card's container | 0.25 | 2.1 | 3.6 |
| large card, alone | 0.25 | 2.2 | 2.7 |
| large card, in the container | 0.25 | 2.2 | 2.7 |

The last column counts both the §3 and the haze deviations in capture
texels, `2.5·b` and `r`. No single deviation in capture texels fits both
scales: the circle alone is closest at 3 texels per unit of haze radius
(2.3), where the card's difference grows to 4.3 and the container circle's
to 8.0. Of 1.67, 1.83, 2 and 2.17 pt per unit of haze radius, 2 is the one
that keeps every element within 2.3 levels. With the haze at 2 pt per unit
and the §3 deviation in capture texels, the card differs by 2.6 and the
container circle by 2.5.

## 7. Verification scenes

An implementation renders these scenes offscreen and the results are reviewed
by looking at the images. GPU output is not pixel-stable across adapters, so
scenes are not compared pixel by pixel; the observations below say what the
images must show, with the measured values alongside.

### Layout

A 402 × 874 pt scene at 3 px/pt with twelve elements at these frames
(x, y, width, height). Rounded rectangles and capsules have continuous
corners, a capsule's radius being half its short side; the circles are
circular.

| # | Family | Shape | Frame |
|---|---|---|---|
| 1 | regular | rounded rectangle, radius 40 | 51, 51.67, 300, 200.33 |
| 2 | clear | rounded rectangle, radius 30 | 51, 276, 300, 80 |
| 3 | regular | capsule, white tint at opacity 0.3, interactive | 101, 380, 200, 80 |
| 4 | regular | capsule, interactive | 121, 484, 160, 55.67 |
| 5 | regular | capsule, interactive | 168, 563.67, 66, 34.33 |
| 6 | regular | container of three 60 pt circles at x = 0, 76, 152 (16 pt apart) | 95, 622, 212, 60 |
| 7 | regular | capsule | 45, 716.33, 40, 40 |
| 8 | regular | capsule | 101, 716.33, 80, 40 |
| 9 | regular | capsule | 197, 706.33, 160, 60 |
| 10 | clear | capsule | 45, 800.33, 40, 40 |
| 11 | clear | capsule | 101, 800.33, 80, 40 |
| 12 | clear | capsule | 197, 790.33, 160, 60 |

### Backdrops

Black; grey 0.5; white; a vertical red | blue split at the scene's centre; an
8 pt black grid on white with 0.5 pt lines; the grid over the split; a
vertical black | white edge at the scene's centre. The split uses red
(230, 38, 38) and blue (26, 90, 230), encoded [chosen].

### Scenes

1. Every backdrop in dark and in light appearance at translucency 0.5.
2. White in dark and light at translucency 0 and 1.
3. The container with its circles moved together until they touch, at rest.
4. The **mixed container**: a regular 300 × 200.33 pt rounded rectangle
   (radius 40) at (51, 120) and a regular 60 pt circle at (171, 360.33) in
   one container, with the same two shapes standing alone at (51, 480) and
   (171, 720.33), on its own 402 × 874 pt scene at 3 px/pt. Black, grey 0.5,
   white, the split and the edge, in dark appearance at translucency 0.5.
5. The **button scene** (§8.1), on its own 402 × 874 pt scene at 3 px/pt,
   over black and over white, in dark and in light appearance at
   translucency 0.5. One row per size group (mini, regular, large) holding a
   "Glass" text button, an icon-only button and an icon-and-title button;
   then, at the regular size, a prominent button, a disabled glass button, a
   disabled prominent button, a red-tinted glass and a red-tinted prominent
   button, a rounded-rectangle and a circle button, a two-line "Two line /
   label" button and a "Glass" button 322 pt wide.
6. The **press sequence**: the regular "Glass" glass button alone over black
   in dark appearance, touched at its centre at t = 0 and released at
   t = 1 s, rendered at t = 0, 0.147, 0.5, 1.215, 1.43 and 2 s.
7. A regular 160 × 80 pt capsule standing alone at (121, 397), its centre on
   the edge, on its own 402 × 874 pt scene at 3 px/pt, in dark appearance at
   translucency 0.5.
8. The **switch scene** (§8.2), on its own 402 × 874 pt scene at 3 px/pt,
   over black, grey 0.5 and white, in dark and in light appearance: an off
   and an on switch; a red-tinted on switch, a red-tinted off switch and a
   blue-tinted on switch; a disabled off and a disabled on switch; a
   "Label" switch 300 pt wide.
9. The **toggle sequence**: an off switch alone over black in dark
   appearance, switched on at t = 0 and off at t = 1 s, rendered at t = 0,
   0.05, 0.1, 0.15, 0.3, 1.1 and 1.5 s.
10. The **slider scene** (§8.3), on its own 402 × 874 pt scene at 3 px/pt,
   over black, grey 0.5 and white, in dark and in light appearance: sliders
   300 pt wide at values 0, 0.3, 0.5 and 1; a red-tinted and a disabled one
   at 0.5; one at 0.5 with a speaker symbol at each end.
11. The **slider sequence**: a 300 pt slider alone over black in dark
   appearance at value 0.2, set to 0.8 at t = 0, rendered at t = 0, 0.05,
   0.1, 0.2, 0.33 and 0.6 s.
12. The **segmented scene** (§8.4), on its own 402 × 874 pt scene at
   3 px/pt, over black, grey 0.5 and white, in dark and in light
   appearance, each control 300 pt wide: "One | Two | Three" with the first
   segment selected, at the regular and at the large size; "One | Two" with
   the second selected; "A | Bb | Ccc | Dddd" with the third selected;
   "Short | A much longer label" with the first selected; three symbol
   segments; a red-tinted and a disabled "One | Two | Three".
13. The **selection sequence**: a 300 pt "One | Two | Three" control alone
   over black in dark appearance, its selection moved from the first to
   the third segment at t = 0, rendered at t = 0, 0.05, 0.1, 0.2, 0.38 and
   0.6 s.

### Observations

- **Frost.** Through the large regular card the grid is not visible; through
  the clear card it is, at the same pitch as outside, with the lines bent in
  the last few points before the edge, and softened: each line spreads over
  about 4 pt, and a row midway between two lines varies with a luma standard
  deviation of 8.5, against about 25 at translucency 0 [measured, over the
  observed grid, whose lines are 2 px at luma 40].
- **Appearance.** Over black, the regular card's interior is dark grey in
  dark appearance (32) and light grey in light (136); the clear card is dark
  grey (32) in both. Over white, dark regular is mid grey (122) and light
  regular is white.
- **Colour through the glass.** Over the split, each card shows red on its
  left and blue on its right, in both families and appearances.
- **Rim.** A thin bright line, about 1 pt, on the top and the bottom edge of
  each element, equally strong (measured on the large card). The model
  expects it to fade toward the left and right sides.
- **Shadow.** Over white and grey, a soft dark fringe below the large regular
  card, darkest against the edge, still visible 20 pt below (244 on white in
  dark appearance) and fading out by about 56 pt; a fainter one above the top
  edge. The model expects the small regular elements' fringe (density 0.04,
  falloff 4) to be at most about 3 levels deep on white and to end about 16 pt
  below the edge. None around the clear elements. Over black, nothing outside
  any element.
- **Translucency.** Over white in dark appearance, the large regular card is
  lighter at 0 (146) and darker at 1 (86) than at 0.5 (122); in light
  appearance it stays white.
- **Sizes.** Elements 7 and 8 render the same recipe. Over white in dark
  appearance the model expects the small regular elements to be lighter than
  the large card (about 185 against 122), since their luminance limit is
  higher and they have no ambient pickup.
- **Union.** The container's circles stay separate at 16 pt; brought
  together they merge into one shape with no seam or hole.
- **Mixed container.** The circle in the container renders the card's
  recipe: over white its interior is mid grey like the card's (122), where the
  standalone circle is lighter (186), and over grey 117 against 135. Over the
  split it shows the card's soft transition from red to blue, where the
  standalone circle's is sharp. Over white and grey it casts the card's soft
  shadow, where the standalone circle's fringe is a few levels deep at most.
  The card renders the same in the container and standing alone.
- **Button.** Every button of the button scene has the frame of the §8.1
  tables, and its glass fills that frame exactly. Text buttons are capsules,
  the two-line one included; the rounded-rectangle button has small corners
  (6.9 pt) and the circle button is round. Over black, glass buttons are dark
  grey with a white label in dark appearance (32) and mid grey with a black
  label in light (132); the prominent button is solid accent blue with a
  white label, the red-tinted glass button has a red label and the
  red-tinted prominent button a red fill. Disabled labels are faint: over
  black, 82 on 32 in dark and 57 on 132 in light. Over white in dark, the
  prominent blue is visibly lighter than over black (32, 156, 248 against
  3, 145, 252).
- **Press.** In the press sequence the button is 1.263 times its idle size
  at 0.147 s, 1.245 times at 0.5 s, 0.932 times at 1.215 s and back to its
  idle size at 2 s. While pressed its interior is lighter at the centre than
  at the ends (about 98 against 73) and uniform from top to bottom; at
  1.215 s it carries no wash. The label scales with the button and stays
  white.
- **Edge.** Over the black | white edge, the standalone circle's dark side
  rises steadily from about 38 at 28 pt from the edge to 84 beside it, then
  steps to 136 and keeps rising to about 180: light from the white side
  reaches across the whole circle, and the capsule of scene 7 shows the same
  spread. In the container the circle ramps smoothly through the edge, as
  the card does.
- **Switch.** Every switch of the switch scene lays out 61 × 28 pt and
  draws a 63 × 28 pt capsule track from the frame's leading edge, 2 pt past
  its trailing edge, with a white 37 × 24 pt knob 2 pt inside the track: at
  the leading end when off, at the trailing end when on. Nothing in the
  switch is glass, and nothing is drawn outside the track. The off track is
  70, 70, 73 over black and 249, 249, 252 over white in dark appearance,
  18, 18, 20 and 197, 197, 199 in light; the on track is solid green, the
  tinted ones solid red and blue over every backdrop, and the red-tinted
  off switch looks like the plain one. The disabled switches are the plain
  ones at half opacity: over black their knobs are 128. The "Label" switch
  has its label at the leading edge, centred on the track, and the track
  at the trailing edge.
- **Toggle.** In the toggle sequence the knob's leading edge is 2 pt from
  the track's leading edge at t = 0, then 8.2, 15.7, 20.1 and 23.7 pt at
  0.05, 0.1, 0.15 and 0.3 s, with no overshoot; at 1.1 s it is back at
  15.7 pt and at 1.5 s at 2 pt. The knob keeps its size and stays opaque
  white throughout. The track is uniformly a third of the way from grey to
  green at 0.1 s and 85 % of the way at 0.3 s; on the way back it is
  60 % of the way to grey at 1.1 s.
- **Slider.** Every slider of the slider scene lays out 31 pt tall and as
  wide as it is given, with a 6 pt capsule track across its full width,
  centred vertically, and a white 37 × 24 pt knob centred on the track:
  flush with the leading end at 0, its leading edge 79 pt in at 0.3, centred
  at 0.5 and flush with the trailing end at 1. Left of the knob the track is
  the tint, accent blue or red; right of it, 25 over black and 255 over
  white in dark appearance, 0 and 230 in light. Over white and grey the knob
  has a soft shadow, about 19 levels deep below its bottom edge on white and
  14 above its top edge, gone 12 pt out; over black none shows. The disabled
  slider is the plain one at half opacity, with a 128 knob over black. With
  symbols, the symbols sit at the ends of the frame and the track runs from
  25 to 264 pt between them.
- **Slider motion.** In the slider sequence the knob's leading edge is
  52.6 pt from the track's leading end at t = 0, then 84, 135, 199 and
  213 pt at 0.05, 0.1, 0.2 and 0.33 s, past its end, and 210.4 pt at
  0.6 s. The knob keeps its size and stays opaque white throughout.
- **Segmented control.** Each control of the segmented scene draws a
  capsule container 32 pt tall (49 pt at the large size), 1 pt taller than
  its frame, divided into equal segments whatever their labels, with no
  separators. The selected segment has a capsule thumb 2 pt inside its
  segment on every side, so the first of three is 96 × 28 pt at x = 2. The
  container is 28, 28, 31 over black and 222, 222, 225 over white in dark
  appearance, 14, 14, 15 and 238, 238, 239 in light; the thumb is 90, 90,
  95 and 226, 226, 231 in dark and white in light. Labels are white in dark
  and black in light, the selected one visibly heavier. The red tint
  changes nothing, and the disabled control is the plain one at half
  opacity, with labels of 128 over black in dark appearance.
- **Selection.** In the selection sequence the thumb's centre is at 50 pt
  from the container's leading edge at t = 0, then 89.5, 152, 229 and
  251.3 pt at 0.05, 0.1, 0.2 and 0.38 s, just past its end, and 250 pt at
  0.6 s; the thumb keeps its size throughout. "Three" is already in the
  heavier weight, and "One" in the lighter, from the first frame after the
  change.

## 8. Controls

A control is drawn from the glass elements of §2 to §5 and the chrome its
section specifies: geometry, states and motion. Lengths are layout points at
the default text size. Colours are encoded 8-bit Display P3 as rendered on the
observed display, and "over black" or "over white" names the backdrop behind
the control. Unless a row says otherwise, observations are at translucency
0.5.

### 8.0 Theme tokens and type scale

Every control label and non-glass chrome element reads the theme's installed
colour roles and type scale.

#### Type scale

| Slot | Size (pt) | Weight | Cap height (pt) | Tag |
|---|---|---|---|---|
| `Title` | 28.0 | Regular | — | chosen |
| `Headline` | 17.0 | SemiBold | 13.0 | measured |
| `Body` | 17.0 | Regular | 13.0 | measured |
| `Subheadline` | 15.0 | Regular | 11.3 | measured |
| `Footnote` | 13.0 | Regular | 10.0 | chosen |
| `Caption` | 12.0 | Regular | — | chosen |

Every default control label (switch, checkbox, slider, stepper, text field,
linear and circular progress indicators, tab and navigation body content) uses
the `Body` slot (`17.0` pt regular, `13.0` pt ink cap height, `"Wi-Fi"` inks
`39.5 × 13.0` pt, `"Volume"` `56.0 × 13.0` pt, `"Please wait..."` `97.0 × 13.5`
pt, `"65%"` `34.0 × 13.0` pt) [measured]. Installing a `16.0` pt `Body` slot
shrinks every control label by `1` pt (`11.5–12.0` pt cap height) and causes
localized perceptual failure over text blocks.

#### Cross-platform typeface and symbols

- **Native optical-sized UI typeface.** On hosts supplying a native
  optical-sized UI geometric sans-serif (`system-ui`), all six typography
  slots (`Title`, `Headline`, `Body`, `Subheadline`, `Footnote`, `Caption`)
  resolve `system-ui` (`family: None`) with OpenType `opsz` tracking point
  size [measured].
- **Cross-platform fallback typeface.** On hosts without that native
  optical-sized UI face (`android`, `linux`, `windows`, `web`), the theme
  installs `"Inter, system-ui, sans-serif"` on all six typography slots:
  `Inter` (SIL OFL-1.1 variable typeface with `wght` `100..900` and `opsz`
  `14..32` optical sizing) is closest in x-height, aperture, and advance
  metrics to the reference UI face, staged via the build tool's font registry
  for those four platform targets only so no font binaries enter the
  repository and native-face hosts remain unbundled [chosen].
- **System symbols and portable icons.** Host-exclusive system symbol
  primitives are compile-time restricted to targets providing that OS symbol
  catalog; portable multi-platform code uses open-source vector icon packs
  while control chrome glyphs remain pure vector paths [chosen].

#### Colour roles (Display P3, 8-bit)

| Role | Light appearance | Dark appearance | Tag |
|---|---|---|---|
| `Background` | `(255, 255, 255)` | `(0, 0, 0)` | measured |
| `Surface` | `(242, 242, 247)` | `(28, 28, 30)` | chosen |
| `SurfaceVariant` | `(242, 242, 247)` | `(44, 44, 46)` | chosen |
| `Border` | `(60, 60, 67)` @ `0.29` | `(84, 84, 88)` @ `0.60` | chosen |
| `Foreground` | `(0, 0, 0)` | `(255, 255, 255)` | measured |
| `MutedForeground` | `(60, 60, 67)` @ `0.60` | `(235, 235, 245)` @ `0.60` | measured |
| `Accent` | `(59, 134, 247)` | `(63, 143, 247)` | measured |
| `AccentForeground` | `(255, 255, 255)` | `(255, 255, 255)` | measured |
| `Error` | `(255, 59, 48)` | `(255, 69, 58)` | chosen |
| `Scrim` | `(0, 0, 0)` @ `0.32` | `(0, 0, 0)` @ `0.50` | chosen |

### 8.1 Button

A button is one standalone, interactive glass element of the regular family
(§5.1): its shape is the button's border shape, and its label is the
element's content (§2, item 5). A button is of one of three **kinds**:

- **Glass**: the glass body with the label drawn on it.
- **Prominent**: the glass body filled with the button's tint under §4.13
  straight-colour coverage (carrying the `0.5` pt darkened-tint outer perimeter
  stroke over `d ∈ [0, 0.5]` pt in light appearance [measured]), with a white
  label.
- **Bordered**: a non-glass button drawn as a continuous capsule whose
  composited fill over the page background renders as `(233, 233, 234)` over
  white in light appearance and `(38, 38, 41)` over black in dark appearance:
  on a linear Display P3 compositing canvas, `(120, 120, 128)` uses straight
  alpha `0.228` in light appearance and `0.105` in dark (equivalent to
  encoded-space alpha `0.16` light and `0.32` dark; applying encoded-space
  `0.32` on a linear canvas renders `(69, 69, 74)`), halved while disabled,
  under the theme's state layer and focus ring, with an accent label (or the
  tint when tinted), using the same size-group typography and insets as the
  glass buttons [measured]. `Borderless` keeps `0.0` pointer hover while
  preserving `0.06` focus and `0.12` press/drag layers so touch-opened menu
  rows carry no hover bar.

The tint defaults to the accent colour, (63, 143, 247) in dark appearance and
(59, 134, 247) in light [measured].

#### Geometry

The button's frame is its label's layout size plus the insets of its size
group, and the glass fills that frame exactly: no part of the chrome reaches
outside it apart from the material's own cast shadow [measured: the drawn
silhouette matches the frame within 0.17 pt for every observed button].
`ControlSize::ExtraSmall` selects the compact group; `ControlSize::Small`
(the default un-sized button) and `ControlSize::Medium` select the regular
group; `ControlSize::Large` and `ControlSize::ExtraLarge` select the large
group.

| Size group | Label text | Line height | Horizontal inset | Vertical inset | Height, one text line |
|---|---|---|---|---|---|
| compact (mini) | 15 pt, regular weight | 18 | 10 | 5 | 28 |
| regular (small, medium) | 17 pt, regular weight | 20.33 | 12.5 | 7 | 34.33 |
| large, extra large | 17 pt, regular weight | 20.33 | 20 | 15 | 50.33 |

All values are measured. Mini maps to compact, small and medium map to
regular, and large and extra large share the large group. The label text is
identified by its ink: "Glass" inks 36 × 11.33 pt in the 28 pt button and
40.33 × 13 pt in the others, and "Continue" inks 67.0 × 13.5 pt centred
vertically inside its `93.0 × 34.5` pt regular capsule (ink top `10.0` pt
below the button's top edge, `0.0 ± 0.5` pt vertical centre offset) [measured].

Observed frames (width × height) [measured]:

| Content | compact | regular | large, extra large |
|---|---|---|---|
| "Glass" | 57.67 × 28 | 70 × 34.33 | 82 × 50.33 |
| "Continue" | 82 × 28 | 93 × 34.5 | 108.67 × 50.33 |
| a filled star symbol | 39.33 × 28.33 | 50 × 34.67 | 62 × 50.67 |
| the symbol, then "Glass" | 85 × 28.62 | 100 × 35 | 112 × 51 |

- **Label placement.** The content is centred in the frame on both axes. A
  multi-line label is centre-aligned and the frame grows by its lines: the
  two-line regular "Two line / label" button is 86.33 × 56.33 pt. A button
  given a larger width keeps its label centred [measured].
- **Symbols.** A symbol is drawn at the label's text size, in the label's
  colour, with the same insets [measured]. An icon-and-title label places
  the symbol first, then 8 pt, then the title, centred vertically on each
  other [fitted: at both text sizes the content width is the symbol's layout
  width, 22 pt at 17 pt and 19.33 pt at 15 pt, plus 8 plus the title's].
- **Shape.** The default shape is a capsule whose radius is half the frame's
  height, for every size and for multi-line labels [measured: fitted corner
  radius equal to half the height within 0.17 pt, 28.17 for the two-line
  button]. Its corners are continuous, like the material's capsules [chosen:
  a circular fit leaves a residual of 0.2 to 0.6 pt, which does not
  separate circular from continuous corners]. A rounded-rectangle shape
  without a radius has radius 4.8 (mini, small), 6.9 (regular) and 8.9
  (large, extra large); with a radius it uses that radius [measured,
  circular fit: a requested 4 drew 3.8 to 4.2]. A circle shape replaces the horizontal inset by the vertical
  one and draws a circle of diameter `min(width, height)` centred in the
  frame: the regular star button is 36 × 34.67 pt with a 34.67 pt circle
  [measured].
- **Hit region.** The frame, extended to at least 44 × 44 pt about its centre
  [chosen: touch hit-testing was not observed; 44 pt is a comfortable
  minimum touch target and keeps the 28 pt buttons reachable].

#### Glass body

The body is an ordinary element of the regular family: it uses the recipe
of §5.1 at its own `m`, the frame's height for every button above [chosen:
the measured interiors below are those §5.1 gives at `m ≤ 60`, and §7
expects about 185 over white in dark appearance]. At `m` = 28, below §5.1's
measured range, the recipe of `m ≤ 60` applies [measured: the mini button's
interior over black equals the regular one's, 31 in dark appearance].
Measured interiors of the regular glass button:

| Appearance | Over black | Over white |
|---|---|---|
| dark | 32 | 184 |
| light | 132 | 252 |

#### States

| State | Glass kind | Prominent kind |
|---|---|---|
| enabled | label white in dark appearance, black in light | fill: the tint; label white |
| tinted | label in the tint colour | fill: the tint; label white |
| disabled | body unchanged; label dimmed | fill: grey; label dimmed |
| pressed | growth and press illumination (below) | growth and press illumination (below) [chosen] |

All entries are measured except the pressed prominent button, which was not
observed and is chosen to move as the glass kind does.

- **Dimmed label.** A disabled label is the colour beneath it plus 50 levels
  per channel in dark appearance and minus 75 levels in light, clamped
  [measured: the same offsets over black and white, on the glass body and
  on the disabled prominent fill: 32 → 82 and 184 → 234 in dark,
  132 → 57 and 252 → 177 in light].
- **Disabled prominent fill.** The tint is dropped: the fill is
  `mix(body, g, k)` with `g = 0.60, k = 0.20` in dark appearance and
  `g = 0.55, k = 0.25` in light [fitted to the fills 56 and 178 over black
  and white in dark, 134 and 224 in light].
- **Disabled presses.** A disabled button does not respond to touches
  [chosen: not observed].
- **Prominent fill.** Rendered fills over the four combinations [measured]:

  | Tint (its colour, dark / light) | Dark, over black | Dark, over white | Light, over black | Light, over white |
  |---|---|---|---|---|
  | accent (0, 145, 255) / (0, 136, 255) | 3, 145, 252 | 32, 156, 248 | 3, 106, 205 | 4, 136, 252 |
  | red (255, 67, 69) / (255, 56, 61) | 252, 66, 69 | 251, 101, 104 | 226, 25, 29 | 252, 56, 61 |
  | green (48, 210, 88) / (52, 199, 90) | 50, 209, 89 | 74, 210, 108 | 38, 159, 69 | 54, 198, 91 |
  | grey (143, 143, 149) | 143, 142, 149 | 158, 157, 162 | 111, 110, 117 | 142, 141, 148 |
  | encoded grey 0.5 (128) | 97 | 144 | 128 | 165 |
  | black | 0 | 0 | 0 | 15 |

  The fill follows the backdrop: over saturated colour stripes (`(81, 166, 104)`
  green and `(55, 109, 234)` blue), a prominent accent button renders
  `(52, 120, 224)` and `(50, 116, 218)` in light appearance (against
  `(58, 132, 244)` over white, top rim `(83, 180, 249)`) and `(70, 150, 244)`
  and `(69, 149, 244)` in dark appearance (against `(63, 142, 247)` over black,
  top rim `(77, 169, 248)`) [measured]. Modulating the tint `T` by the glass
  body luma `Y_b = Y(C_body)` reproduces both regimes:
  `C_prom,light = T · (0.60 + 0.40·Y_b)` and
  `C_prom,dark = sat(T + 0.12·max(Y_b − 0.16, 0)·(1 − T))` [fitted]. The
  fill carries no §4.13 edge gradient (flat out to the silhouette) [measured],
  while the §4.12 rim highlight remains visible at the top and bottom edges
  (`+14` to `+25` levels in the accent channels over the interior) [measured].
- **Tinted glass label.** The label takes the tint colour [measured:
  rendered red labels 238, 94, 99 and 252, 195, 197 over black and white in
  dark appearance, 174, 30, 37 and 222, 69, 76 in light]. Like the fill it
  shifts with the backdrop; this specification draws it in the tint colour
  [chosen: same open law as the prominent fill].
- **Focus.** Not observed: the reference device has no keyboard focus. An
  implementation that shows a focused state states its own choice.

#### Press motion

A **press progress** `p` drives the pressed state: 0 at rest, 1 pressed. A
touch that begins in the hit region drives `p` toward 1 by the **press
spring**. Release or cancellation drives it toward 0 by the **release
spring**. Each spring starts from the current `p` and its velocity [chosen:
only a full press from rest and a release from a settled press were
observed]. `p` starts at the touch event [chosen: the observed motion began
0.05 s after touch-down and 0.02 to 0.03 s after touch-up, which is input and
display latency, not part of the control].

Both springs act on a unit mass [fitted: three captures of the regular
button at 48 frames per second, width and height fitted separately; every fit
lies within 1.5 rad/s and 0.03 of these values, with a residual below 1.1 %
of the motion's amplitude]:

| Spring | Natural frequency ω0 | Damping ratio ζ | Stiffness ω0² | Damping 2ζω0 | Period 2π/ω0 |
|---|---|---|---|---|---|
| press | 28.2 rad/s | 0.65 | 795 | 36.7 | 0.223 s |
| release | 15.8 rad/s | 0.385 | 250 | 12.2 | 0.398 s |

From rest, the press spring peaks at `p` = 1.07 at 0.147 s and is within 2 %
of 1 after 0.23 s. From a settled press, the release spring reaches −0.27 at
0.215 s and +0.07 at 0.43 s, and is within 2 % of 0 after 0.66 s.

- **Growth.** The whole button (silhouette, radii and label) scales
  uniformly about the frame's centre by `s = 1 + 0.245·p` [measured: the
  regular "Glass" button held 1.2444 in width and 1.2468 in height in three
  captures, peaked at 1.263 and fell to 0.932 after release, as the springs
  give]. The recipe keeps the idle `m` (§5.5). Only the regular 66 × 34.33 pt
  button was observed: the same factor at every size and for both kinds is
  [chosen].
- **Press illumination.** While pressed, the surface applies a touch-localized,
  chroma-preserving lift inside the glass pass (without an opaque white wash
  overlay) with spatial falloff

  ```
  φ = sat(p) · (1 − 0.37·u²),   u = min(|p_pixel − x_touch| / max(w/2, 40), 1)
  ```

  boosting rim specular by `1 + 0.35·φ` and lifting body color via
  `C + φ · 0.22 · (1 − C) · (0.65 + 0.35·C)` [measured]. The label keeps its
  colour while pressed [measured].
- **Drag.** A touch that moves while pressed keeps `p` at 1 and stretches
  the button toward the touch, keeping its area [measured: horizontal drags
  of 20 and 80 pt]:

  | Drag distance | Centre offset toward the touch | Length along the drag | Length across |
  |---|---|---|---|
  | 20 pt | 0.17 pt | ×1.0027 | ×0.9985 |
  | 80 pt | 1.31 pt | ×1.0154 | ×0.9864 |

  The factors are relative to the grown size. Between 0 and 80 pt the
  offset and the factors interpolate linearly through these rows, beyond
  80 pt they stay at the 80 pt row, and they apply along any direction
  [chosen]. They follow the touch through the press spring and return with
  the release spring on release [measured: the centre and the aspect
  returned with the release motion].
- **Leaving the button.** The press held while the touch was 39 pt outside
  the grown silhouette [measured: an 80 pt drag]. The press stays active, and
  a release fires the button's action, while the touch is within 70 pt of
  the hit region; farther out the press cancels: `p` returns by the release
  spring and no action fires [chosen: neither the cancel distance nor the
  action was observed].
- **Setting.** The motion and the wash were observed with the translucency
  setting the device then had, which read 0 before and after; that they do
  not depend on the setting or the appearance is [chosen].

### 8.2 Switch

A switch shows a boolean: a **track** with a **knob** that sits at the
track's leading end when the switch is off and at its trailing end when it
is on. At rest neither part is glass: the track and the knob are flat
fills, and the switch casts no shadow and draws no rim. Glass appears only
on the knob while a touch holds it (below).

**Reference.** Geometry and motion were observed on a mobile reference capture
(`402 × 874` pt at `3 px/pt`) and are tagged [measured: simulator] or
[fitted: simulator].

#### Geometry

| Part | Size | Position |
|---|---|---|
| layout frame | 61 × 28 | — |
| track | 63 × 28, capsule | leading edge on the frame's leading edge, centred vertically |
| knob | 37 × 24, capsule | 2 pt inside the track's top and bottom; 2 pt from the track's leading end when off, 2 pt from its trailing end when on |

All values are [measured: simulator, within 1/3 pt]. The size is the same
at every control size, mini through extra large, and the size group has no
effect. The track is 2 pt longer than the layout frame and overhangs its
trailing edge by 2 pt; the overhang takes no layout space [measured:
simulator]. The knob travels 22 pt.

- **Corners.** The track and the knob are capsules whose radii are half
  their heights, 14 and 12. Their corners are continuous, like the
  material's capsules [chosen: the 1/3 pt sampling does not separate
  circular from continuous corners].
- **Label.** A switch with a label lays the label out at the leading edge
  of its frame and the track at the trailing edge, centred on each other
  vertically; the frame takes the width it is given [measured: simulator,
  a 300 pt "Label" switch, whose label inks 39 × 13 pt like plain 17 pt
  regular text in the primary label colour].
- **Direction.** In a right-to-left layout the switch is mirrored: off is
  at the leading end, which is then on the right [chosen: not observed].
- **Hit region.** The frame, extended to at least 44 × 44 pt about its
  centre, and the label when there is one [chosen: touch hit-testing was
  not observed; 44 pt is a comfortable minimum touch target].

#### Colours

| Part | Dark appearance | Light appearance |
|---|---|---|
| knob | white, opaque | white, opaque |
| off track | (235, 235, 245) at alpha 0.30 over the backdrop | (60, 60, 67) at alpha 0.30 over the backdrop |
| on track | the tint, opaque; default Display P3 green (`[0.4066, 0.8080, 0.4038]`) | the tint, opaque; default Display P3 green (`[0.3954, 0.7694, 0.4000]`) |

All entries are [chosen: the simulator's rendering, awaiting a device
capture]. The off track blends in encoded space [fitted: simulator, the
blend reproduces the rendered off track over black, grey 0.5 and white
within 1 level: 70, 160, 249 in dark appearance and 18, 108, 197 in
light]. The on track rendered the same colour over every backdrop
[measured: simulator].

#### States

| State | Track | Knob |
|---|---|---|
| off | off fill | white, at the leading end |
| on | the tint | white, at the trailing end |
| tinted | the tint replaces the on fill only; the off fill is unchanged | unchanged |
| disabled | as enabled, then the whole switch at opacity 0.5 | as enabled, at opacity 0.5 |
| pressed | as at rest | grown glass lens (below) [chosen] |

- **Tint.** The tint defaults to measured Display P3 green,
  `[0.4066, 0.8080, 0.4038]` in dark appearance and `[0.3954, 0.7694, 0.4000]`
  in light [measured].
  Alternate tints [chosen: simulator rendering]: red, (255, 66, 69) in dark
  appearance and (255, 56, 60) in light.
- **Disabled.** The enabled switch is composited over the backdrop at
  opacity 0.5, track and knob together [fitted: simulator, within 1 level
  over black, grey 0.5 and white in both appearances: the knob 128 over
  black and 192 over grey; the dark off track 35, 144 and 252]. A
  disabled switch does not respond to touches [chosen: not observed].
- **Focus.** Not observed. An implementation that shows a focused state
  states its own choice.

#### Toggle motion

A **toggle progress** `q` places the knob: its leading edge is
`2 + 22·q` pt from the track's leading end, 0 off and 1 on. When the value
changes, `q` moves toward the new end by the **toggle spring**, a
critically damped spring on a unit mass:

| Spring | Natural frequency ω0 | Damping ratio ζ | Stiffness ω0² | Damping 2ζω0 |
|---|---|---|---|---|
| toggle | 21 rad/s | 1 | 441 | 42 |

[fitted: simulator, four changes at 60 frames per second, on and off;
every fit lies within ω0 20.6 to 21.5 rad/s and ζ 0.98 to 1.01, with a
residual below 2.5 % of the travel.] From rest the knob covers 28 % of
its travel after 0.05 s, 62 % after 0.1 s and 99 % after 0.3 s, and it
does not overshoot.

- **The motion is the switch's own.** A value change made with an
  animation moves the knob by the toggle spring whatever the animation
  asks for: a change requested with a linear 1.5 s animation moved exactly
  like one with the default animation. A change that explicitly disables
  animation moves the knob to its new end in the next frame [measured:
  simulator].
- **Track fill.** The on fill is drawn over the off fill with an opacity
  `c` that moves toward 1 when the switch turns on and toward 0 when it
  turns off, starting with the knob, by a critically damped spring of
  ω0 = 11.2 rad/s turning on and 20.2 rad/s turning off [fitted:
  simulator, two changes each way, residual below 6.2 % of the fade]. The
  fade is uniform along the track [measured: simulator, within the
  capture's colour resolution]. `c` reaches 0.31 after 0.1 s and 0.85
  after 0.3 s turning on, and 0.91 after 0.2 s turning off.
- **Knob.** The knob keeps its size and stays opaque white during the
  toggle [measured: simulator, 37 × 24 within 1/3 pt in every frame].
- **Start.** `q` and `c` start at the value change [chosen: the observed
  motion began 0.022 to 0.027 s after the change was made, which is the
  render pipeline, not part of the control]. A change during the motion
  starts the spring from the current `q`, `c` and their velocities
  [chosen: only changes from rest were observed].

#### Touch

Nothing in this subsection was observed: every value is [chosen],
awaiting a touch capture. The values make the knob a glass lens while it
is held, which is the part of the switch that shows the material.

- **Press.** A touch that begins in the hit region drives a press
  progress `p` toward 1 by a spring of ω0 = 28.2 rad/s and ζ = 0.65;
  release or cancellation drives it toward 0 by a spring of
  ω0 = 15.8 rad/s and ζ = 0.385 [chosen: the button's press and release
  springs, §8.1, so that the controls respond alike].
- **Lens.** While pressed or dragged, the knob scales about its centre by
  `1 + 0.60·p`, to `59.2 × 38.4` pt held (`+5.2` pt overhang above and below the
  `28` pt track), and becomes a clear-family glass lens (§5.2) tuned for the
  `28` pt track (`primary_shift = +12.0` pt, `primary_depth = 7.5` pt,
  `rim_shift = -18.0` pt, `rim_depth = 3.0` pt, `rim_ramp = [-2.0, 0.0]` pt,
  `rim_mix = 0.75`) with track rim reflection, spectral edge dispersion, and
  anti-pinch affine velocity stretch (`ε_v = 0.12 · tanh(|v_x| / 600.0)`),
  interpolating from a frosted resting endpoint (`blur_radius = 4.5` pt, white
  wash alpha `0.42`) while fading out its opaque white fill over
  `smoothstep(0.05, 0.55, p)` [measured].
- **Overscroll.** Dragging past either track end applies asymptotic rubber-band
  translation `limit · (Δ / (|Δ| + limit))` with `limit = 9.0` pt and subtle
  parallel stretch (`+10 %` parallel, `−5 %` cross-axis squash) [fitted].
- **Tap.** A touch that ends in the hit region without having moved more
  than 10 pt toggles the value at touch-up, with the toggle motion above,
  while `p` returns to 0 [chosen].
- **Drag.** A touch that moves more than 10 pt horizontally drags the
  knob: `q` follows the touch's horizontal offset divided by the 22 pt
  travel, clamped to [0, 1]. At touch-up the value becomes on when
  `q ≥ 0.5` and off otherwise, and `q` settles by the toggle spring from
  its position and velocity [chosen]. While dragged, the track fill
  follows `c = q` [chosen].
- **Leaving the switch.** The press stays active while the touch is
  within 70 pt of the hit region; farther out it cancels, `p` returns to
  0 and the value does not change [chosen: the button's distance, §8.1].

#### Checkbox

A checkbox toggle pairs a rounded square indicator box at the leading edge
with a `Body` (`17.0` pt, §8.0) label at the trailing edge.

- **Geometry.** A `16.0 × 16.0` pt (`15.5–16.0` pt) rounded square with
  corner radius `3.5` pt (`0.22 · side`), separated from its label by a
  `10.0` pt horizontal layout gap (`10.5` pt ink gap), vertically centred
  on the label [measured]. Hit region extends to at least `44 × 44` pt with
  the `70` pt cancel distance of §8.1 [chosen].
- **Colours.** Unchecked: transparent interior with a `1.5` pt `Border`
  outline [chosen]. Checked: filled opaque accent (`(59, 134, 247)` light,
  `(63, 143, 247)` dark) with a check mark drawn in **white `(255, 255, 255)`
  in light appearance** and **black `(0, 0, 0)` (canvas background cutout)
  in dark appearance** [measured]. Disabled dims fill and outline to opacity
  `0.5` [chosen].
- **Check mark.** Stroked with round caps and joins at width `2.0` pt
  (`0.125 · side`) inside `[0.22, 0.70] × [0.25, 0.72]` of the `16 × 16` pt
  box (`7.5 × 7.5` pt ink span) [measured].
- **Mixed (indeterminate) state.** Uses the same `16.0 × 16.0` pt rounded box
  (corner radius `3.5` pt, `10.0` pt label spacing, `44 × 44` pt hit target)
  filled with opaque accent (dimmed to opacity `0.5` while disabled) and a
  centred horizontal dash stroked across `[0.24, 0.76]` of the box width at
  `y = 0.50`, width `2.0` pt (`0.125 · side`), round caps, drawn in white
  `(255, 255, 255)` in light appearance and black `(0, 0, 0)` in dark
  appearance, carrying the same hover/press state layer and focus ring
  [chosen].

### 8.3 Slider

A slider shows a value in a closed range as a position along a **track**:
a **knob** sits at that position, and the part of the track before the
knob is **filled** with the tint. At rest neither part is glass: the track
and the knob are flat fills, and the knob casts a soft shadow. Glass
appears only on the knob while a touch drags it (below).

**Reference.** Geometry and motion were observed on a mobile reference capture
(`402 × 874` pt at `3 px/pt`) and are tagged [measured: simulator] or
[fitted: simulator].

#### Geometry

Let the frame be `W × 31` pt and `v` the value mapped to [0, 1] in the
range.

| Part | Size | Position |
|---|---|---|
| layout frame | the proposed width × 31 | — |
| track | `W` × 6, capsule | across the full width, centred vertically |
| knob | 37 × 24, capsule | centred on the track; its leading edge `v · (W − 37)` pt from the track's leading end |
| fill | from the track's leading end to the knob's centre | under the knob |

All values are [measured: simulator, within 1/3 pt; the track 5.84 pt by
coverage, the knob's leading edge within 0.5 pt at `v` = 0, 0.3, 0.5 and
1 on a 300 pt slider], except the fill's end, which the opaque knob hides
[chosen: the knob's centre, so that no gap can open between the fill and
the knob]. The slider takes the width it is given and has no intrinsic
width; the height and the parts are the same at every control size,
mini through extra large [measured: simulator].

- **Label spacing.** A labelled slider places its `Body` (`17.0` pt, `20.02` pt
  natural line height, §8.0) label above the `31` pt slider row with `5.0` pt
  vertical spacing between the label band and the slider row, keeping the `6` pt
  track aligned on integer pixel rows [measured].
- **Corners.** The track and the knob are capsules, radius 3 and 12, with
  continuous corners [chosen: the 1/3 pt sampling does not separate
  circular from continuous corners].
- **End symbols.** A slider with a minimum and a maximum value label
  places them at the leading and the trailing end of the frame, centred
  vertically on the track, drawn at the label text size in the label
  colour, and runs the track between them with about 12 pt of space on
  each side [measured: simulator, speaker symbols at 17 pt on a 300 pt
  slider: the symbols ink 2.7 to 12.7 and 275 to 297.3 pt, the track runs
  from 25 to 264 pt]. The 12 pt between each symbol's layout box and the
  track is [chosen: the symbols' layout boxes were not observed].
- **Steps.** A slider with a step draws no tick marks [measured:
  simulator, a step of 0.25]; its value is rounded to the nearest step
  [chosen: not observed during a drag].
- **Direction.** In a right-to-left layout the slider is mirrored: the
  minimum is at the right [chosen: not observed].
- **Hit region.** The knob, extended to at least 44 × 44 pt about its
  centre [chosen: touch hit-testing was not observed].

#### Colours

| Part | Dark appearance | Light appearance |
|---|---|---|
| knob | white, opaque | white, opaque |
| fill | the tint, opaque | the tint, opaque |
| unfilled track | white at alpha 0.098 over the backdrop | black at alpha 0.098 over the backdrop |
| knob shadow | black, alpha 0.095, Gaussian σ = 4.66 pt, offset 2.38 pt down | the same |

All entries are [chosen: the simulator's rendering, awaiting a device
capture]. The tint defaults to the accent colour, (63, 143, 247) in dark
appearance and (59, 134, 247) in light, and rendered the same over every
backdrop [measured: simulator].

- **Unfilled track.** Blends in encoded space [fitted: simulator, the blend
  reproduces the rendered track over black, grey 0.5 and white within
  1 level: 25, 140, 255 in dark appearance and 0, 115, 230 in light].
- **Shadow.** The shadow is the knob's capsule, blurred by a Gaussian of
  σ = 4.66 pt, moved 2.38 pt down, filled black at alpha 0.095 and drawn
  under the knob over the track and the backdrop; it is the same in both
  appearances [fitted: simulator, a separable Gaussian edge model through
  the knob's centre reproduces the measured shadow profile (`−6..−1` levels
  above, `−15..−4` levels below over `1..7` pt) with RMSE `0.59` levels over
  white].

#### States

| State | Track | Knob |
|---|---|---|
| enabled | fill and unfilled track as above | white, shadowed |
| tinted | the tint replaces the fill colour only | unchanged |
| disabled | as enabled, then the whole slider at opacity 0.5 | as enabled, at opacity 0.5 |
| dragging | as at rest | grown glass lens (below) [chosen] |

- **Tint.** Rendered red tint [chosen: simulator rendering]:
  (255, 66, 69) in dark appearance and (255, 56, 60) in light.
- **Disabled.** The enabled slider is composited over the backdrop at
  opacity 0.5, symbols included [fitted: simulator, within 1 level: over
  black the knob 128, the dark fill 0, 73, 128 and the dark unfilled track
  13; over grey 0.5 the knob 192 and the light fill 64, 132, 192]. A
  disabled slider does not respond to touches [chosen: not observed].
- **Focus.** Not observed. An implementation that shows a focused state
  states its own choice.

#### Value motion

The knob's drawn position follows a **display value** `u` instead of the
value itself. When the value is changed from outside the slider, `u` moves
to it by the **value spring**, on a unit mass:

| Spring | Natural frequency ω0 | Damping ratio ζ | Stiffness ω0² | Damping 2ζω0 |
|---|---|---|---|---|
| value | 15.6 rad/s | 0.79 | 243 | 24.6 |

[fitted: simulator, four changes of 0.6 of the range at 60 frames per
second, up and down; every fit lies within ω0 15.5 to 15.7 rad/s and
ζ 0.789 to 0.791, with a residual below 0.6 % of the travel.] From rest,
`u` covers 20 % of the change after 0.05 s, 53 % after 0.1 s and 93 %
after 0.2 s, overshoots by 1.8 % at 0.33 s and is within 0.5 % after
0.5 s.

- **The motion is the slider's own.** A value change made with an
  animation moves the knob by the value spring whatever the animation
  asks for: a change requested with a linear 1.5 s animation moved exactly
  like one with the default animation. A change that explicitly disables
  animation moves the knob in the next frame [measured: simulator].
- **Fill.** The fill's end follows the knob's centre, so it moves with `u`
  [chosen: hidden under the knob].
- **Knob.** The knob keeps its size and stays opaque white during the
  motion [measured: simulator, 37 × 24 within 1/3 pt in every frame].
- **Start.** `u` starts at the value change [chosen: the observed motion
  began 0.020 to 0.023 s after the change was made, which is the render
  pipeline]. A change during the motion starts the spring from the current
  `u` and its velocity [chosen: only changes from rest were observed].

#### Touch

Nothing in this subsection was observed: every value is [chosen],
awaiting a touch capture. The values make the knob a glass lens while it
is dragged, which is the part of the slider that shows the material.

- **Press.** A touch that begins in the hit region drives a press
  progress `p` toward 1 by a spring of ω0 = 28.2 rad/s and ζ = 0.65;
  release or cancellation drives it toward 0 by a spring of
  ω0 = 15.8 rad/s and ζ = 0.385 [chosen: the button's press and release
  springs, §8.1, so that the controls respond alike]. A touch elsewhere on
  the track does nothing so enclosing scroll views scroll undisturbed.
- **Mouse and pen.** A mouse or pen press on the track outside the
  `37 × 24` pt resting knob jumps the value immediately to the pointer's
  position along the knob travel and tracks the pointer directly while
  dragged; a press inside the `37 × 24` pt knob does not jump and drags
  relatively from the press offset, driving the same press lens and elastic
  overscroll [chosen].
- **Lens.** While pressed, the knob scales about its centre by
  `1 + 0.60·p`, to `59.2 × 38.4` pt held, and becomes a clear-family glass lens
  (§5.2) with tightened peripheral bevel (`primary_shift = -11.0` pt,
  `primary_depth = 7.5` pt, `rim_shift = +7.5` pt, `rim_depth = 4.5` pt,
  `rim_mix = 0.50`) so the `6` pt track stays straight through the interior,
  interpolating from a frosted resting endpoint (`blur_radius = 4.5` pt, white
  wash alpha `0.42`) with rim reflection, spectral edge dispersion, and
  anti-pinch affine velocity stretch, fading its white fill and shadow along
  `smoothstep(0.05, 0.55, p)` [measured].
- **Elastic overscroll and value indicator.** Dragging past either end of the
  track rubber-bands the lens up to `±14.0` pt (`+10 %` parallel stretch /
  `−5 %` cross-axis squash) and shifts the track itself up to `±4.5` pt with
  `+1.5 %` longitudinal stretch (`−0.75 %` thickness compression) [fitted].
  When a value indicator bubble is shown above the knob, it renders as a
  continuous-corner regular-family glass capsule (§5.1) rather than an opaque
  bordered card [chosen].
- **Drag.** While pressed, the value follows the touch: it moves by the
  touch's horizontal offset divided by `W − 37`, clamped to [0, 1] and
  rounded to the step if there is one. `u` equals the value during the
  drag, without the value spring, and the value is reported as it changes
  [chosen].
- **Release.** At release the value stays where the drag left it, `p`
  returns to 0 and the knob shrinks back to 37 × 24 [chosen].
- **Leaving the slider.** The drag continues wherever the touch goes,
  vertically included, until release; it never cancels [chosen: a drag
  that has started is the user's intent to set the value].

### 8.4 Segmented control

A segmented control selects one of a few options laid out side by side:
a capsule **container** divided into equal **segments**, each holding one
option's label, and a capsule **thumb** under the selected segment. At
rest no part is glass: the container and the thumb are flat fills, with
no shadow and no rim. Glass appears only on the thumb while a touch drags
it (below).

**Reference.** Geometry and motion were observed on a mobile reference capture
(`402 × 874` pt at `3 px/pt`) and are tagged [measured: simulator] or
[fitted: simulator].

#### Geometry

Let the frame be `W` wide with `n` segments.

| Size group | Frame height | Container height | Thumb height |
|---|---|---|---|
| mini, small, regular | 31 | 31 | 27 |
| large, extra large | 48 | 48 | 44 |

All values are [measured: simulator, within 1/3 pt]. Mini, small and
regular are identical, and so are large and extra large.

- **Container.** A capsule `W` wide matching the frame's height (no
  vertical overhang) [measured]. The control takes the
  width it is given.
- **Segments.** The container is divided into `n` segments of width
  `W / n`, whatever their labels: "Short" and "A much longer label" each
  get half [measured: simulator, 2, 3 and 4 segments at 300 and 402 pt].
  No separators are drawn between segments [measured: simulator].
- **Thumb.** A capsule inset 2 pt on every side from the selected
  segment: `W / n − 4` wide and the container's height minus 4 [measured:
  simulator, within 0.05 pt horizontally].
- **Labels.** Each label is centred in its segment on both axes, in `17.0` pt
  text (`13.0` pt cap height): regular weight when its segment is not selected
  and medium weight when it is [measured: `"Day"` `28.0 × 15.5` pt, `"Week"`
  `42.0 × 13.0` pt, `"Month"` `46.5 × 13.0` pt in a `296 × 31` pt control at
  `2 px/pt`]. The text size is the same at the large size [measured: simulator].
  A symbol label is drawn at the size of 17 pt text, centred [measured:
  simulator, a filled star inks 18.7 × 17.3 pt; chosen: the 17 pt size,
  matching that ink].
- **Corners.** The container and the thumb are capsules with continuous
  corners [chosen: the 1/3 pt sampling does not separate circular from
  continuous corners].
- **Direction.** In a right-to-left layout the segments are laid out from
  the right [chosen: not observed].
- **Hit region.** Each segment, extended vertically to at least 44 pt
  about the container's centre [chosen: touch hit-testing was not
  observed].

#### Colours

| Part | Dark appearance | Light appearance |
|---|---|---|
| container | (117, 117, 130) at alpha 0.239 over the backdrop | (115, 115, 123) at alpha 0.122 over the backdrop |
| thumb | (235, 235, 245) at alpha 0.30 over the container | white, opaque |
| labels, selected or not | white | black |

All entries are [chosen: the simulator's rendering, awaiting a device
capture]. Both translucent fills blend in encoded space [fitted:
simulator, the blends reproduce the rendered colours over black, grey 0.5
and white within 1 level: the dark container 28, 125, 222, the light
container 14, 126, 238 and the dark thumb 90, 158, 226 in the red
channel].

#### States

| State | Container and thumb | Labels |
|---|---|---|
| enabled | as above | as above |
| tinted | unchanged: the tint has no effect | unchanged |
| disabled | as enabled, then the whole control at opacity 0.5 | as enabled, at opacity 0.5 |
| dragging | the thumb becomes a glass lens (below) [chosen] | as above |

- **Tint.** A red tint left every pixel unchanged [measured: simulator].
- **Disabled.** The enabled control is composited over the backdrop at
  opacity 0.5, labels included [fitted: simulator, within 1 level: the
  labels 128 over black in dark appearance and 127 over white in light;
  the dark container's alpha halves to 0.122 and the dark thumb's
  combined alpha from 0.467 to 0.235]. A disabled control does not respond
  to touches [chosen: not observed].
- **Focus.** Not observed. An implementation that shows a focused state
  states its own choice.

#### Selection motion

The thumb's drawn position follows a **display position** `s`, the
selected index as a real number; the thumb's leading edge is
`s · W / n + 2`. When the selection changes, `s` moves to the new index by
the **selection spring**, on a unit mass:

| Spring | Natural frequency ω0 | Damping ratio ζ | Stiffness ω0² | Damping 2ζω0 |
|---|---|---|---|---|
| selection | 15.7 rad/s | 0.85 | 246 | 26.7 |

[fitted: simulator, five changes of one and two segments at 60 frames per
second, in both directions; every fit lies within ω0 15.71 to 15.73 rad/s
and ζ 0.850 to 0.851, with a residual below 0.3 % of the travel. A sixth
change, whose recording dropped five frames at the start, is left out.]
From rest, `s` covers 20 % of the change after 0.05 s, 51 % after 0.1 s
and 89 % after 0.2 s, overshoots by 0.6 % at 0.38 s and is within 0.1 %
after 0.6 s.

- **Every change animates.** A selection change moves the thumb by the
  selection spring whether it was made with an animation, with a linear
  1.5 s animation, or with animation explicitly disabled [measured:
  simulator].
- **Thumb.** The thumb keeps its size and colour during the motion
  [measured: simulator, 28 pt tall and of constant width in every frame].
- **Labels.** The labels switch weight at the change, in the first frame
  after it, before the thumb has moved [measured: simulator].
- **Start.** `s` starts at the selection change [chosen: the observed
  motion began 0.019 to 0.032 s after the change was made, which is the
  render pipeline]. A change during the motion starts the spring from the
  current `s` and its velocity [chosen: only changes from rest were
  observed].

#### Touch

Nothing in this subsection was observed: every value is [chosen],
awaiting a touch capture. The values make the thumb a glass lens while it
is dragged, which is the part of the control that shows the material.

- **Tap.** A touch that ends in a segment's hit region without having
  moved more than 10 pt selects that segment at touch-up, with the
  selection motion above [chosen].
- **Press.** A touch that begins on the selected segment drives a press
  progress `p` toward 1 by a spring of ω0 = 28.2 rad/s and ζ = 0.65;
  release or cancellation drives it toward 0 by a spring of
  ω0 = 15.8 rad/s and ζ = 0.385 [chosen: the button's press and release
  springs, §8.1, so that the controls respond alike].
- **Lens.** While pressed, the thumb scales about its centre by
  `1 + 0.15·p`, to about the container's height at the regular size and
  7 pt into each neighbouring segment of a 300 pt, three-segment control,
  and becomes a clear-family glass element (§5.2)
  over the container and the labels: its fill is drawn at opacity
  `1 − max(p, 0)` over the glass [chosen: a lens that shows the labels it
  passes over, kept small enough to stay inside the neighbouring
  segments]. The glass element is drawn at opacity `max(p, 0)`, so it
  fades in and out with the press while the fill fades the other way
  [chosen: no part is glass at rest].
- **Drag.** While pressed, `s` follows the touch: it is the selected
  index plus the touch's horizontal offset divided by `W / n`, clamped to
  [0, n − 1]. At release the segment nearest to `s` becomes selected, and
  `s` settles to it by the selection spring from its position and
  velocity, while `p` returns to 0 [chosen].
- **Leaving the control.** The drag continues wherever the touch goes
  until release; it never cancels [chosen].

### 8.5 Stepper

A stepper adjusts an integer value by discrete steps through a pair of
adjacent buttons — a decrement end (`−`) and an increment end (`+`) —
joined into one continuous capsule at the trailing edge of an optional label,
separated internally by a centred vertical hairline divider. At rest no part
is glass: the pill carries a flat fill, a centred divider, and flat icons.

**Reference.** Geometry, divider dimensions, icon span and colours were
measured from `2 px/pt` reference captures (`260 × 80` pt) in light and dark
appearances; states and press motion are [chosen].

#### Geometry

- **Buttons.** Two `46.0 × 32.0` pt ends joined across a `1.0` pt centred
  vertical divider seam (`93.0 × 32.0` pt capsule in all), centred vertically
  in the row [measured]. A row shorter than `32` pt caps each button's height
  without changing its width [chosen].
- **Central divider.** A `1.0` pt wide, `24.0` pt tall vertical rule centred
  horizontally on the seam and inset `4.0` pt from the top and bottom of the
  `32` pt pill (`y = 28.0..52.0` pt inside a pill at `y = 24.0..56.0` pt)
  [measured]. The seam never opens as a background-coloured gap [measured].
- **Label spacing.** `12` pt minimum spacing between the `Body` (`17.0` pt,
  §8.0) label at the leading edge and the pill at the trailing edge [chosen].
- **Corners.** Each end rounds its outer two corners to half its height
  (`16.0` pt continuous capsule radius) and leaves its inner two corners at
  `0` pt along the central divider [measured].
- **Icons.** Centred `−` and `+` strokes of width `2.0` pt and total span
  `13.0` pt (half-length `6.5` pt, `0.203 · height`), centred in each
  `46 × 32` pt half [measured].
- **Direction.** The decrement end leads the pair: left of increment in
  a left-to-right layout, and right of increment in a right-to-left
  layout, with the rounded outer corners mirrored accordingly [chosen].
- **Hit region.** Each button keeps its `46` pt horizontal bounds so the
  central divider never overlaps targets, and extends vertically to at least
  `44` pt centred on the button, with the `70` pt release cancel
  distance of §8.1 [chosen].
- **Control sizes.** `ControlSize::Small` is the measured default above; other
  `ControlSize` values scale the end geometry, label spacing, divider inset,
  and icon stroke monotonically while keeping the `0.203 · height` icon
  half-length ratio:

  | Control size | End size (`w × h`, pt) | Label spacing (pt) | Divider vertical inset (pt) | Icon stroke (pt) | Tag |
  |---|---|---|---|---|---|
  | `ExtraSmall` | `38.5 × 26.0` | `8.0` | `3.5` | `1.75` | chosen |
  | `Small` (default) | `46.5 × 32.0` | `12.0` | `4.0` | `2.0` | measured |
  | `Medium` | `52.5 × 36.0` | `12.0` | `4.5` | `2.1` | chosen |
  | `Large` | `58.5 × 40.0` | `14.0` | `5.0` | `2.25` | chosen |
  | `ExtraLarge` | `64.5 × 44.0` | `16.0` | `5.5` | `2.5` | chosen |

#### Colours

| Part | Dark appearance | Light appearance |
|---|---|---|
| button fill | `(18, 18, 19)` over `#000000` (`(118, 118, 128)` @ `0.15` encoded / `0.0338` linear) [measured] | `(238, 238, 239)` over `#FFFFFF` (`(118, 118, 128)` @ `0.12` encoded / `0.1771` linear) [measured] |
| central divider | `(83, 83, 86)` [measured] | `(185, 185, 187)` [measured] |
| icons (`−`, `+`) | `#FFFFFF` `(255, 255, 255)` [measured] | `#000000` `(0, 0, 0)` [measured] |

#### States

| State | Button fill | Icons |
|---|---|---|
| enabled | as above, with state layer and press tint | as above |
| tinted | unchanged: the tint has no effect | unchanged |
| end at limit / disabled | as enabled, at opacity 0.5, no state layer or focus ring | as enabled, at opacity 0.5 |
| focused (enabled) | as enabled, with a 2 pt accent focus ring 2 pt outside the half-capsule | as enabled |

- **Disabled and range limits.** Disabling the whole control fades both
  ends (and the label through the backend); reaching a bound of the
  stepper's range (`value <= start` for decrement, `value >= end` for
  increment) disables only that end, fading its fill and icon to
  opacity `0.5` while leaving the opposite end interactive [chosen].
- **State layer.** Hover and focus draw the theme's state layer at
  opacity `0.06`; press draws it at opacity `0.12` with press tint
  [chosen].

#### Press motion

- **Hover and focus.** Eased over `ln(0.05) / ln(1 − 0.22) / 60 ≈ 0.201` s
  [chosen].
- **Press and release.** Driven by the press (`ω0 = 28.2 rad/s, ζ = 0.65`)
  and release (`ω0 = 15.8 rad/s, ζ = 0.385`) springs of §8.1 [chosen].

### 8.6 Text and search fields

A text field, a secure field, and a navigation search field share a
borderless, transparent container under the theme's state layer, carrying an
optional inside label (or a prompt standing in when no label view is
present), an optional placeholder, editable text (masked with `*` for a
secure field), an animated floating label, a blinking caret, and a selection
highlight. At rest no part is glass.

**Reference.** Resting typography and vertical spacing match the two-line
`Name` / value layout; focus outlines and animations are [chosen].

#### Geometry

- **Container.** Borderless and transparent at rest (`10` pt circular focus
  outline corner radius) with a minimum size of `120 × 36` pt (the menu
  picker variant uses `10` pt borderless track-filled corners) [chosen].
- **Typography.** Resting placeholder, value, and floating label text use
  `17` pt regular body text with a `20.33` pt line height [measured].
- **Insets.** Content is flush horizontally (`0` pt inset) and inset `6` pt
  vertically, with a `25.0` pt top-to-top pitch between the floating label
  and value text (`21.0` pt label band plus `4.0` pt clearance; in an `80` pt
  viewport with `12` pt padding, `"Name"` ink sits at `y = 21.0..33.5` pt and
  `"Ada Lovelace"` ink at `y = 46.0..59.0` pt, `38.0` pt combined ink height
  vertically centred in the container) [measured]; a single-line field with
  neither inside label nor floating prompt centres its text vertically inside
  the container [chosen].
- **Floating label.** Rests vertically centred in the container; while
  the field holds focus or content, it keeps its full `1.0` scale (`17` pt,
  `20.02` pt natural line height) and moves `6.0` pt below the container's top
  edge (aligning `"Name"` at `y = 21.0..33.0` pt and value at
  `y = 46.0..58.5` pt inside an `80` pt padded viewport; `8.0` pt pushes the
  floating label `2.0` pt low to `y = 23.0` pt) [measured].
- **Focus outlines.** While focused and enabled, an accent outline of
  width `1.5` pt sits flush inside the container's edge (`0.75` pt inset,
  corner radius `9.25` pt), and the theme's `2` pt accent focus ring sits
  `2` pt outside the container [chosen].
- **Search field.** Inside a navigation bar, a searchable view mounts an
  unlabelled field carrying the search prompt, `56` pt tall (matching the
  `6` pt vertical insets, `21` pt floating prompt band, and body line
  height without clipping), inset `16` pt from the bar's leading and
  trailing edges and `8` pt below the bar row [chosen].
- **Control sizes.** `ControlSize::Small` is the measured default above; other
  `ControlSize` values scale field dimensions, vertical inset, floating label
  top offset, focus-outline corner radius, and typography monotonically:

  | Control size | Label pitch (pt) | Min size (`w × h`, pt) | Vertical inset / float top (pt) | Text / line height (pt) | Corner radius (pt) | Tag |
  |---|---|---|---|---|---|---|
  | `ExtraSmall` | `20.0` | `96.0 × 28.0` | `4.0` | `14.0 / 17.0` | `8.0` | chosen |
  | `Small` (default) | `25.0` | `120.0 × 36.0` | `6.0` | `17.0 / 20.33` | `10.0` | measured |
  | `Medium` | `27.0` | `140.0 × 40.0` | `7.0` | `18.0 / 22.0` | `11.0` | chosen |
  | `Large` | `30.0` | `164.0 × 46.0` | `8.0` | `19.0 / 24.0` | `12.0` | chosen |
  | `ExtraLarge` | `33.0` | `188.0 × 52.0` | `9.0` | `21.0 / 26.0` | `14.0` | chosen |

#### Colours

| Part | Dark appearance | Light appearance |
|---|---|---|
| container fill & border | transparent (menu picker uses `track`) | transparent (menu picker uses `track`) |
| value and floating label | white | black |
| placeholder | (235, 235, 245) at alpha 0.6 | (60, 60, 67) at alpha 0.6 |
| caret, inner focus outline, focus ring | accent `(10, 132, 255)` | accent `(0, 122, 255)` |
| selection highlight | accent at alpha 0.3 | accent at alpha 0.3 |

#### States

| State | Container | Label, value and placeholder |
|---|---|---|
| enabled | transparent, with state layer on hover/focus | as above |
| tinted | unchanged: the tint has no effect | unchanged |
| disabled | transparent, no state layer or outlines | each at opacity 0.5 |
| focused (enabled) | inner 1.5 pt accent outline and outer 2 pt accent focus ring | label floats to top; caret blinks |

- **State layer.** Hover and focus draw the theme's state layer at
  opacity `0.06`; press draws it at opacity `0.12` with press tint
  [chosen].

#### Motion

- **Floating label.** Any change of focus or content transitions the
  label's scale and offset by `ease_out` over
  `ln(0.05) / ln(1 − 0.22) / 60 ≈ 0.201` s [chosen].
- **State layer and focus.** Eased over `0.201` s, with the press and
  release springs of §8.1 [chosen].
- **Caret blink.** Fades smoothly to opacity `0.0` and back over a
  `1000` ms cycle, stepped at `16` ms intervals [chosen].

### 8.7 Tab bar

A tab bar is a standalone regular-family glass capsule floating as a compact
centered pill above the container's bottom edge (or docked at the leading edge
in sidebar placement), holding one item per tab with no hairline divider beyond
the glass element's rim highlight and cast shadow. The selected item carries an
inset translucent capsule highlight under its icon and title and tints its icon
and title with the accent colour.

**Reference.** Compact bottom pill geometry, bottom clearance, stacked
icon-and-label layout, label typography, resting pill colours, and active lens
optics were measured from `2 px/pt` reference captures (`400 × 260` pt) and
`60` fps glide captures; wide horizontal bar metrics and focus rings are
[chosen].

#### Geometry

- **Compact / vertical bar** (`width < 600` pt, or sidebar strip): bar
  thickness `62.0` pt (capsule radius `31.0` pt), item minimum extent `64` pt,
  compact floating bottom-pill item minimum width `90.0` pt (`360.0 × 62.0` pt
  for four tabs inside a `402` pt viewport) with `21.0` pt bottom floating
  clearance and `0` pt extra horizontal pill padding, horizontal label inset
  `12` pt, vertical icon-to-label box spacing `1.5` pt [measured].
- **Compact vertical item typography and placement.** When an icon is present
  in the floating pill, items stack vertically: a `23.0` pt medium symbol
  (`~33 × 28` pt symbol layout box; at `2 px/pt`, home symbol ink `55 × 48` px
  and search symbol ink `44 × 45` px, matching reference within `0–1` px) sits
  with `1.5` pt vertical box spacing (`11–12` px ink gap at `2 px/pt`) above
  the `10.0` pt Medium (`500`) label (`7.0–7.5` pt cap height: `"Home"` inks
  `28.0 × 7.0` pt, `"Search"` `33.0 × 8.0` pt), both horizontally centred in
  the item slot with the label bottom-aligned inside the upper-icon/lower-label
  slot (`y = 218.5..225.5` pt within a bar at `y = 177.0..239.0` pt, `13.5` pt
  above the bar's bottom edge) [measured]. Both symbol and label tint with
  `Accent` when selected and `Foreground` / `MutedForeground` when unselected
  [measured].
- **Wide / horizontal bar** (`width >= 600` pt): bar height `48` pt,
  item minimum width `64` pt, horizontal label inset `16` pt, inline icon size
  `18.0` pt, inline icon-to-label gap `8.0` pt [chosen].
- **Surface.** A standalone regular-family glass capsule spanning the
  floating pill bounds (`tab_bar_surface`), or the docked band extended through
  adjacent safe-area edges for a sidebar strip [measured].
- **Selection highlight and item chrome.** The resting selection highlight is a
  continuous capsule `54.0` pt tall (`4` pt vertical inset) and
  `slot_width + 5.0` pt wide (`95.0 × 54.0` pt on a four-tab `360 × 62` pt bar),
  clamped `4` pt inside the bar's leading and trailing edges so outer tabs sit
  concentric with the bar's end caps [measured]. Item hover/focus chrome keeps
  a `4` pt inset continuous capsule inside each item slot [measured].
- **Hit region.** Each item extends vertically to at least `44` pt with
  the `70` pt release cancel distance of §8.1 [chosen].

#### Colours

| Part | Dark appearance | Light appearance |
|---|---|---|
| bar surface | regular glass capsule (§5; `(32, 32, 32)` over black) [measured] | regular glass capsule (§5; `(249–252, 249–252, 249–252)` over white) [measured] |
| divider | none (glass rim and shadow) | none (glass rim and shadow) |
| selected highlight | black at alpha `0.45` in linear space (recessed `22` inside `32` over black, `101` inside `134` over mid-grey, translucent over vivid backdrops) [fitted] | black at alpha `0.075` in encoded space (`231` inside `249` over white, translucent over vivid backdrops) [measured] |
| selected foreground (icon & label) | `Accent` `(63, 143, 247)` [measured] | `Accent` `(59, 134, 247)` [measured] |
| unselected foreground (icon & label) | `Foreground` `(255, 255, 255)` / `MutedForeground` `(235, 235, 245)` @ `0.60` [measured] | `Foreground` `(0, 0, 0)` / `MutedForeground` `(60, 60, 67)` @ `0.60` [measured] |

#### States

- **Selected indicator.** Draws one shared continuous capsule pill beneath the
  tab labels at rest (`95 × 54` pt on a four-tab bar, clamped `4` pt from the
  outer bar edges), composited as pure-black `Normal` blending (`Linear` alpha
  `0.45` in Dark, `SrgbEncoded` alpha `0.075` in Light) so both appearances
  remain translucent across isolated layers over neutral and vivid backdrops
  alike [measured / fitted].
- **Hover, focus, press, drag, and tap-glide.** Each item wears a focus/hover
  state layer (`0.0` pointer hover, `0.06` focus, `0.0` press/drag so settled
  selection pills keep their resting shading after touch or drag release and
  adjacent items never split the backdrop) and a `2` pt accent focus ring `2`
  pt outside its `4` pt inset capsule. While pressed or dragged, the shared
  pill grows by `+22%` width and `+33%` height (`~116 × 72` pt overhanging top
  and bottom of the `62` pt bar) with uniform affine velocity stretch-squash
  (`ε_v = 0.12 · tanh(|v_x| / 600.0)`), asymptotic rubber-band overscroll
  (`±14.0` pt past bar edges), and a clear-family refractive lens over the tab
  labels fading via `smoothstep(0.05, 0.55)` [measured]. On a non-dragged tap
  selection change, a `320` ms one-shot pulse briefly fades out the resting
  pill and reveals the lifted refractive lens (`+18%` width, `+26%` height)
  mid-glide before settling back to rest [measured].
- **Disabled item.** Draws no pointer target [chosen].

#### Motion

- **Selection transition.** Gliding between tabs runs on a spring
  (`T_r = 0.400` s, `ζ = 0.850`) and responds to horizontal/sidebar pointer
  drags [chosen].
- **Item state layer.** Hover and focus ease over `0.201` s; press and
  release run on the §8.1 springs, and drag snap-back uses the §6 jelly drag
  springs [chosen].

### 8.8 Navigation bar and bar items

At rest, top navigation bars and bottom toolbars leave their background
transparent with no hairline separator (`toolbar_surface` provides the
standalone regular-family glass capsule surface primitive when an explicit bar
surface is requested). Bar items sit horizontally inside the bar, and a pushed
destination presents an interactive back button at the leading edge.

**Reference.** Inline navigation bar title typography and vertical placement
were measured from `400 × 260` pt `2 px/pt` captures; medium/large heights,
back chevron geometry, and page transition motion are [chosen].

#### Geometry

- **Bar heights.** `44.0` pt for inline top bars inside a tab container
  (inline title `"Home"` centred at `y = 16.0..28.5` pt, optical centre
  `22.25` pt) and bottom bars, `64.0` pt for standalone top-level automatic
  navigation bars carrying top-bar breathing inset (inline title `"Root"` at
  `y = 26.0..38.5` pt, optical centre `32.25` pt, body content centred below
  at `y = 155.5..168.5` pt in a `260` pt viewport) [measured], and `96` pt
  for medium and large bars (`44` pt inline title slot, `52` pt medium/large
  title slot with `8` pt bottom inset) [chosen].
- **Inline title.** `17.0` pt `SemiBold` (`12.5–13.0` pt cap height) on the
  inline navigation bar title [measured].
- **Insets and spacing.** Leading and trailing bar groups inset `16` pt
  from the bar edges, with `8` pt spacing between adjacent items and
  between titles and adjacent items (`16` pt title leading/trailing
  inset when no adjacent item occupies that edge) [chosen].
- **Bar items.** Semantic toolbar actions default to icon-only display
  where supported, styled through §8.1 button looks (`Plain` /
  `Borderless` without a glass capsule, or `Glass` / `Bordered` /
  `Prominent` as capsule buttons) [chosen].
- **Back button.** `44 × 44` pt frame placed `8` pt from the leading
  edge and `0` pt from the top edge (`44 × 44` pt hit region with the
  `70` pt cancel distance of §8.1) [chosen].
- **Back chevron.** Open chevron stroked at width `2.5` pt with vertical
  half-height `0.22 · height` and horizontal span `0.22 · height`:
  pointing left (`<`) in left-to-right layout and mirrored right (`>`)
  in right-to-left layout [chosen].

#### Colours

| Part | Dark appearance | Light appearance |
|---|---|---|
| bar surface | transparent at rest | transparent at rest |
| separator | none | none |
| back chevron | accent `(10, 132, 255)` | accent `(0, 122, 255)` |

#### States

- **Back button.** Wears the theme's capsule state layer over a clear
  surface (`0.06` hover and focus, `0.12` press with press tint) and a
  `2` pt accent focus ring `2` pt outside its bounds [chosen].
- **Toolbar buttons.** Follow §8.1 button states [chosen].

#### Motion

- **Page transition.** `350` ms duration on cubic-bezier
  `(0.2, 0.0, 0.0, 1.0)`, `30` pt shared-axis slide distance, and `0.35`
  fade-through threshold [chosen].
- **Back button and bar items.** Hover and focus ease over `0.201` s;
  press and release run on the §8.1 springs [chosen].

### 8.9 Menus and pop-ups

One pop-up menu look serves menu button pop-ups, menu picker pop-ups and
context menus (including text-field context menus). For anchored overlay
presentations, the panel covers the triggering anchor (`cover_trigger`,
top-aligned and horizontally centred on the trigger) [measured] and morphs
as a single continuous-corner regular-family glass surface (easing its corner
radius from the pill capsule `max_r = 0.5 · min(w, h)` to `r_1 = 34.0` pt
across `smoothstep(0.35, 1.0, q)` and updating its size law `m(t) = min(w(t), h(t))`
each frame) [measured] driven by anisotropic springs: horizontal `T_r = 0.350` s,
`ζ = 0.700` (`~4.6%` overshoot) and vertical `T_r = 0.304` s, `ζ = 0.600`
(`~9.5%` vertical overshoot) on present; horizontal `T_r = 0.160` s,
`ζ = 0.850` and vertical `T_r = 0.240` s, `ζ = 0.950` (snappy horizontal
contraction ahead of vertical collapse for a teardrop silhouette) on dismiss
[fitted]. The
trigger's own chrome hands off immediately (`[0.0, 0.0]`) [measured], its label
fades across `[0.55, 0.96]` on present and re-emerges across `[0.90, 1.0]` on
dismiss [fitted], and menu content reveals clipped to the interpolated rounded
surface with opacity across `[0.62, 0.98]` on present (`[0.55, 1.0]` on dismiss),
scale `0.75 -> 1.0` across `[0.15, 0.92]`, and Gaussian blur `15.0 -> 0.0` pt
across `[0.55, 0.98]` on present (`[0.65, 1.0]` on dismiss) [fitted]. Standalone borderless popup windows
that lack a scene backdrop retain the fallback opaque elevated surface
(`water-rs/waterui#2003`). The trigger of a menu picker wears the §8.6
field container with a trailing dropdown indicator.

**Reference.** Presentation geometry and motion above are calibrated
against 60 fps menu open/dismiss captures; fallback opaque popup geometry
and colours below are [chosen].

#### Geometry

- **Panel.** A continuous-corner rounded rectangle with `34` pt corners, a
  `0.5` pt outline border and a cast shadow of blur `24` pt offset `(0, 8)` pt;
  a pop-up window reserves the elevation extent `3 × 24 + 8 = 80` pt on every
  side [measured / chosen].
- **Width and padding.** Width is clamped to `[250, 280]` pt, estimated at
  `8` pt per character before text layout and widened by `12` pt plus the
  widest shortcut hint when commands carry hints; the panel insets rows by
  `8` pt vertically [measured].
- **Rows and dividers.** Each single-line row is `45` pt tall (grown by
  the supporting line's intrinsic height when a command carries a subtitle)
  with `20` pt horizontal text inset; each divider row is
  `2 × 8 + 0.5 = 16.5` pt tall with a `0.5` pt hairline centred vertically
  and `20` pt horizontal inset [measured].
- **Selected and highlighted rows.** Both selected picker rows and hovered or
  pressed command rows draw an inset continuous full-capsule highlight inset
  `8` pt horizontally and `2` pt vertically inside the row bounds [measured].
- **Menu picker field.** Uses the §8.6 field container (`10` pt circular
  corners, minimum `120 × 36` pt, `12` pt horizontal and `8` pt vertical
  insets, `8` pt label-to-value spacing) and reserves `24` pt inside the
  trailing inset (`12` to `36` pt from the trailing edge, mirrored in RTL)
  for a pair of `1.8` pt stroked chevrons spaced `±1.5` pt vertically with
  leg half-width `0.18` of the indicator band's shorter side; the pop-up
  opens `6` pt below the field at the field's width [chosen].

#### Colours

| Part | Dark appearance | Light appearance |
|---|---|---|
| menu panel fill | (44, 44, 46) opaque | (242, 242, 247) opaque |
| menu panel border and divider | (84, 84, 88) at alpha 0.6 | (60, 60, 67) at alpha 0.29 |
| menu panel shadow | black at alpha 0.18 | black at alpha 0.18 |
| selected picker row | accent `(10, 132, 255)` at alpha 0.14 | accent `(0, 122, 255)` at alpha 0.14 |
| command label and picker value | white | black |
| destructive command label | (255, 69, 58) | (255, 59, 48) |
| shortcut hint and picker chevrons | (235, 235, 245) at alpha 0.6 | (60, 60, 67) at alpha 0.6 |
| disabled command label and hint | disabled foreground | disabled foreground |

#### States

- **Menu rows.** Command and submenu rows sit on a clear surface wearing the
  theme's foreground-tinted state layer (`0.06` hover/focus, `0.12` press with
  press tint, tint focus indicator) clipped to the `8 × 2` pt inset continuous
  full-capsule row highlight; disabled rows take disabled foreground and ignore
  taps [measured / chosen].
- **Menu picker field.** Enabled, hovered, pressed and focused states
  follow §8.6 (`0.06` hover/focus, `0.12` press, `1.5` pt inner accent
  outline and `2` pt outer focus ring). While disabled, the container fill,
  selected value and dropdown chevrons dim to opacity `0.5`, with no state
  layer or focus outlines [chosen].

#### Motion

- **Pop-up entrance.** The pop-up panel enters from opacity `0.0` and
  scale `0.96` to `1.0` over `120` ms with `cubic_bezier(0.2, 0.0, 0.0, 1.0)`
  [chosen].
- **Row and field state layers.** Hover and focus ease over
  `ln(0.05) / ln(1 − 0.22) / 60 ≈ 0.201` s; press and release follow the
  §8.1 springs [chosen].

### 8.10 Sheets

A sheet rises from the viewport's bottom edge as a modal presentation surface
covering the lower region of the viewport over a dimming modal scrim. The
theme realizes both the standalone regular-family glass sheet surface
(`surfaces::sheet` / `Glass::sheet_surface`, §5.1) and the `WidgetTheme::sheet`
(`SheetLook`) modal sheet chrome (container surface, maximum width, corner
radius, grabber pill, and modal `Scrim` token).

**Reference.** Sheet surface geometry, detent proportions, grabber pill
dimensions, modal scrim opacities, and presentation/dismissal springs are
[chosen] (no dedicated sheet motion capture has been recorded yet).

#### Geometry

- **Container width and placement.** A non-fullscreen sheet docks flush at
  the viewport's bottom edge, centred horizontally, with width
  `min(viewport_width, 640.0)` pt (`SHEET_MAX_WIDTH = 640.0` pt) [chosen].
  A `FullScreen` detent fills the entire viewport width and height with no
  scrim gap and no grabber pill [chosen].
- **Detent heights.** Height resolves against `available_height`:
  - `Medium`: `0.50 · available_height` [chosen].
  - `Large`: `0.90 · available_height` [chosen].
  - `Fraction(f)`: `clamp(f, 0.0, 1.0) · available_height` [chosen].
  - `Height(h)`: `clamp(h, 0.0, available_height)` [chosen].
  - `FullScreen`: `available_height` [chosen].
- **Upper corners.** Continuous superellipse corners (`CornerCurve::Continuous`,
  exponent `2.02`) of radius `min(38.0, m / 2)` pt (`SHEET_CORNER_RADIUS = 38.0`
  pt) on non-fullscreen sheets, where `m = min(width, height)` is the sheet
  surface's shorter side; `0` pt on `FullScreen` sheets [chosen].
- **Bottom corners.** Square (`0` pt radius) at both bottom-left and
  bottom-right corners so the sheet meets the viewport's bottom edge with no
  bottom corner cutout [chosen].
- **Grabber pill (drag handle).** Shown horizontally centred at the top of
  every dismissible non-fullscreen sheet (omitted on non-dismissible and
  `FullScreen` sheets): a capsule `36.0` pt wide × `5.0` pt tall (corner
  radius `2.5` pt), with `8.0` pt vertical padding above and `8.0` pt below
  (`21.0` pt total grabber band height) [chosen].
- **Composition.** The glass surface (`surfaces::sheet`) uses the §5.1
  regular-family recipe keyed to `m` (at large sheet sizes, `0.25` capture
  scale with the §4.10 cast shadow and rim highlight along the rounded upper
  edge). When grouped via `surfaces::group` with a `Role::Container` surface,
  the group takes container union smoothing (`30` pt); standing alone or with
  controls, it takes standalone smoothing (`8` pt) [chosen].

#### Colours (Display P3, 8-bit)

| Part | Dark appearance | Light appearance | Tag |
|---|---|---|---|
| glass sheet surface | regular glass element (§5.1) | regular glass element (§5.1) | chosen |
| modal `SheetLook` surface (`Surface`) | `(28, 28, 30)` opaque | `(242, 242, 247)` opaque | chosen |
| grabber pill (`MutedForeground` @ `0.40`) | `(235, 235, 245)` @ `0.24` effective alpha (`0.60 × 0.40`) | `(60, 60, 67)` @ `0.24` effective alpha (`0.60 × 0.40`) | chosen |
| modal scrim (`Scrim` token) | `(0, 0, 0)` @ `0.50` | `(0, 0, 0)` @ `0.32` | chosen |
| border and fill (glass mode) | none beyond glass rim and §5.1–§5.4 recipe | none beyond glass rim and §5.1–§5.4 recipe | chosen |

#### States and Motion

- **Material stability.** At rest and under interaction inside its content,
  the sheet surface keeps its §5.1 recipe and silhouette unchanged (§5.5)
  [chosen].
- **Dismissal and detent drag.** When dismissible, tapping the scrim,
  pressing Escape / platform back, or swiping downward past `50 %` of the
  current detent height (or releasing downward faster than `600` pt/s)
  dismisses the sheet; non-dismissible sheets suppress grabber, scrim tap,
  and swipe dismissal [chosen]. Multi-detent sheets track vertical pointer
  drag `1:1` between the smallest and largest detents, apply rubber-band
  resistance `12 · Δ / (Δ + 24)` pt past the maximum detent, and snap to the
  nearest detent on release [chosen].
- **Presentation and dismissal springs** (unit mass, §9):
  - **Present**: `T_r = 0.400` s (`ω0 = 15.71` rad/s), `ζ = 0.85` (`k = 246.7`,
    `c = 26.7`) — smooth upward slide with `0.6 %` peak overshoot [chosen].
  - **Dismiss**: `T_r = 0.350` s (`ω0 = 17.95` rad/s), `ζ = 1.00` (`k = 322.3`,
    `c = 35.9`) — critically damped exit with zero overshoot [chosen].
  - **Detent snap**: `T_r = 0.380` s (`ω0 = 16.53` rad/s), `ζ = 0.85`
    (`k = 273.4`, `c = 28.1`) [chosen].
  - **Scrim fade**: scrim alpha scales linearly with normalized vertical
    presentation progress `p ∈ [0, 1]` [chosen].

### 8.11 Code blocks

A fenced code block displays a language header, an accessible copy action
button, and syntax-highlighted monospace source inside a rounded container.

**Reference.** Every value is [chosen].

- **Container.** Continuous-corner rounded rectangle of radius `12.0` pt,
  `0.5` pt outline in `Border`, filled with `SurfaceVariant` (`(242, 242, 247)`
  light, `(44, 44, 46)` dark) or a regular-family glass surface when explicitly
  mounted over a chromatic backdrop, with `14.0` pt inner padding on all sides
  and `8.0` pt vertical spacing between the header row and the code body
  [chosen].
- **Typography.** Code text uses `Font::from(Body).monospaced()` (tracking the
  installed `Body` size, `17.0` pt at default scale, §8.0); the header language
  label uses `Caption` (`12.0` pt medium) in `MutedForeground` [chosen].
- **Copy action.** Trailing header button styled as a compact borderless/glass
  capsule (§8.1 compact metrics), tinted `MutedForeground` at rest and `Accent`
  while confirming copy feedback [chosen].

### 8.12 Progress indicators

Linear and circular progress indicators draw an unfilled neutral track and an
accent-filled determinate bar or arc, with optional top label and bottom value
label in the `Body` slot (`17.0` pt, §8.0).

**Reference.** Dimensions, track colours, arc cap geometry and label spacing
were measured from `2 px/pt` reference captures (`300 × 80` pt linear,
`160 × 80` pt circular); indeterminate cycle timings are [chosen].

#### Linear indicator

- **Geometry.** Capsule bar `4.0` pt tall (default width `120.0` pt, radius
  `2.0` pt), filled from the leading edge to `v · width` (mirrored in RTL)
  [measured]. Top label band `20.0` pt tall (matching `17.0` pt `Body`) with
  `7.0` pt spacing above the bar; bottom value label band with `7.0` pt
  spacing below the bar (`"Please wait..."` at `y = 14.5..28.0` pt, bar at
  `y = 38.0..42.0` pt, `"65%"` at `y = 51.5..64.5` pt in a `300 × 80` pt
  frame; increasing bottom spacing to `8.0` pt shifts the `4` pt bar up by
  `0.5` pt) [measured].
- **Colours (encoded space).** Unfilled track `(120, 120, 128)` at alpha
  `0.17` in light appearance (`(232, 232, 233)` over white) and alpha `0.34`
  in dark appearance (`(41, 41, 43)` over black); filled bar in opaque accent
  (`(59, 134, 247)` light, `(63, 143, 247)` dark) [measured].
- **Motion.** Determinate value transitions ease in-out over `250` ms;
  indeterminate `35 %`-width segment sweeps across the track over a `1800` ms
  cycle [chosen].

#### Circular indicator

- **Geometry.** `20.0 × 20.0` pt outer diameter ring, stroke width `2.5` pt
  (centreline radius `8.75` pt) [measured]. Determinate arc sweeps clockwise
  from `−π/2` (`12` o'clock) across `v · 2π` with **butt (flat) stroke caps**
  (`Cap::Butt`) so the start edge terminates cleanly at `−π/2` without
  overhanging counter-clockwise into the fourth quadrant [measured: at
  `v = 0.65`, blue spans `0°..234°` clockwise with zero blue at `350°`].
  Top label band `20.0` pt tall with `7.0` pt spacing above the ring; bottom
  value label spacing `7.0` pt below (`"Please wait..."` at `y = 6.5..20.0` pt,
  ring at `y = 30.0..50.0` pt, `"65%"` at `y = 59.5..72.5` pt in a `160 × 80`
  pt frame) [measured].
- **Colours (encoded space).** Full unfilled ring track `(232, 232, 232)` in
  light appearance and `(42, 42, 44)` in dark appearance; active arc in opaque
  accent [measured].
- **Motion.** Indeterminate arc sweeps between `15 %` and `70 %` of the
  circumference over a `1400` ms cycle while rotating two full turns; the
  loading morph indicator rotates a `28` pt rounded square (`0.25..0.5` corner
  share, `3` morphs per turn) inside a `48` pt frame over `6000` ms [chosen].

### 8.13 Wheel picker

A wheel picker renders a scrolling drum of `5` visible rows centred on the
selected value, wrapped in a regular-family continuous-corner glass drum chrome
(§5.1, with backdrop refraction, rim highlight, and content dispersion) and a
subtle continuous-corner rounded selection highlight band behind the centred
row.

**Reference.** Every value is [chosen].

#### Geometry

| Control size | Min width (pt) | Row height (pt) | Horizontal inset (pt) | Label spacing (pt) | Drum radius (pt) | Band radius / inset (pt) | Selected / unselected text (pt) | Tag |
|---|---|---|---|---|---|---|---|---|
| `ExtraSmall` | `124.0` | `26.0` | `12.0` | `6.0` | `12.0` | `8.0 / 6.0` | `14.0 Medium / 13.0 Regular` | chosen |
| `Small` (default) | `156.0` | `32.0` | `16.0` | `8.0` | `16.0` | `10.0 / 8.0` | `17.0 Medium / 16.0 Regular` | chosen |
| `Medium` | `180.0` | `36.0` | `18.0` | `8.0` | `18.0` | `12.0 / 8.0` | `19.0 Medium / 17.0 Regular` | chosen |
| `Large` | `204.0` | `40.0` | `20.0` | `10.0` | `20.0` | `14.0 / 10.0` | `21.0 Medium / 19.0 Regular` | chosen |
| `ExtraLarge` | `228.0` | `44.0` | `22.0` | `10.0` | `22.0` | `16.0 / 10.0` | `23.0 Medium / 21.0 Regular` | chosen |

#### Colours (Display P3, 8-bit)

| Part | Light appearance | Dark appearance | Tag |
|---|---|---|---|
| drum chrome | regular-family glass surface (§5.1) with content dispersion | regular-family glass surface (§5.1) with content dispersion | chosen |
| selection highlight band | `Track` `(120, 120, 128)` @ `0.14` (halved when disabled) | `(255, 255, 255)` @ `0.14` (halved when disabled) | chosen |
| focus ring | `2.0` pt outer ring (`2.0` pt gap) in subtree tint or `Accent` | `2.0` pt outer ring (`2.0` pt gap) in subtree tint or `Accent` | chosen |
| selected row label | `Foreground` `(0, 0, 0)` | `Foreground` `(255, 255, 255)` | chosen |
| unselected row label | `MutedForeground` | `MutedForeground` | chosen |

### 8.14 Lists

List presentation adapts row metrics, style geometry (`ListStyleMetrics`),
separator visibility, backdrop, section cards, and selection chrome to
`ListStyle` (`Automatic`, `Plain`, `Inset`, `Grouped`, `InsetGrouped`, and
`Sidebar`).

**Reference.** Every value is [chosen].

#### Metrics by style

| Style | One-line height (pt) | Row inset (`h × v`, pt) | Outer inset / corner radius (pt) | Section gap / row gap (pt) | Divider inset (`lead / trail`, pt) & mode | Section header / footer (pt) | Tag |
|---|---|---|---|---|---|---|---|
| `Automatic` / `Plain` | `44.0` | `16.0 × 11.0` | `0.0 / 0.0` | `0.0 / 0.0` | `16.0 / 0.0` (`All`) | `36.0 / 28.0` | chosen |
| `Inset` | `44.0` | `16.0 × 11.0` | `16.0 / 6.0` | `0.0 / 0.0` | `16.0 / 16.0` (`WithinSection`) | `32.0 / 24.0` | chosen |
| `Grouped` | `44.0` | `16.0 × 11.0` | `0.0 / 0.0` | `12.0 / 0.0` | `16.0 / 0.0` (`WithinSection`) | `38.0 / 30.0` | chosen |
| `InsetGrouped` | `44.0` | `16.0 × 11.0` | `16.0 / 16.0` | `14.0 / 0.0` | `16.0 / 16.0` (`WithinSection`) | `38.0 / 30.0` | chosen |
| `Sidebar` | `36.0` | `12.0 × 8.0` | `8.0 / 10.0` | `10.0 / 2.0` | `12.0 / 12.0` (`None`) | `30.0 / 20.0` | chosen |

#### Surfaces and chrome by style

- **`Automatic` / `Plain`.** Transparent resting rows with a `0.03` state-layer
  alternate-row wash and `0.5` pt `Border` separators under every row [chosen].
- **`Inset`.** `16.0` pt outer horizontal inset, transparent resting rows with
  a `6.0` pt rounded `0.03` state-layer alternate-row wash, and symmetrically
  `16.0` pt inset `WithinSection` separators [chosen].
- **`Grouped`.** Grouped canvas backdrop (`Surface` in light appearance,
  `Background` in dark), full-width section cards (`Background` light,
  `Surface` dark) bounded by top and bottom `0.5` pt `Border` hairlines, and
  `WithinSection` separators [chosen].
- **`InsetGrouped`.** Grouped canvas backdrop (`Surface` light, `Background`
  dark) with `16.0` pt horizontally inset, `16.0` pt rounded section cards
  (`Background` light, `Surface` dark) outlined by a `0.5` pt `Border` hairline
  and `WithinSection` separators [chosen].
- **`Sidebar`.** Compact `36.0` pt rows (`28.0` pt editing controls, `2.0` pt
  row gap, no separators) over a regular-family glass backdrop surface (§5.1,
  `surfaces::container`), with `10.0` pt rounded translucent selection pills
  (`state_layer` @ `0.10` light / `0.16` dark; `UnemphasizedSelection` @
  `0.10`) and translucent `Surface` @ `0.80` lifted drag pills [chosen].

### 8.15 Modal dialogs

A modal alert dialog floats centred over a dimming modal backdrop as a compact
regular-family glass card (§5.1) with large rounded corners, a soft outer cast
shadow, leading-aligned headline and secondary-tone body copy (or a centred
regular-weight title when no supporting message is present), and equal-width
`48.0` pt capsule action buttons along its lower edge.

**Reference.** Card geometry, corner profile, typography metrics, scrim
opacities, button slot heights and spacing, and cast-shadow falloff are
**[measured]** / **[fitted]** from `3 px/pt` captures across `390 × 844` pt and
`402 × 874` pt viewports in light and dark appearances over solid white
`(255, 255, 255)`, mid-grey `(128, 128, 128)`, and black `(0, 0, 0)` backdrops
(covering single-button, two-button destructive, two-button neutral, title-only,
three-button stacked, and multi-line copy dialogs). Only the narrow-viewport
minimum width floor and outer viewport margins on sub-`368` pt screens are
**[chosen]**.

#### Geometry

- **Container width and viewport margins.** Card width is `320.0` pt on both
  `390` pt (`35.0` pt margins) and `402` pt (`41.0` pt margins) viewports
  [measured]; on narrower screens it clamps inside `[256.0, 320.0]` pt with
  `24.0` pt horizontal and vertical viewport margins (`viewport_padding`)
  [chosen].
- **Outer corner profile.** The card silhouette measures `33.2` pt equivalent
  circular radius at `45°` (continuous superellipse fit `R = 40.2` pt,
  `p = 2.52`, RMSE `0.07` pt) [measured]. Rendered through `RoundedRectangle(34.0)`
  on circular corners, the `45°` silhouette matches at `33.1–33.2` pt [fitted].
- **Inner padding and vertical rhythm.** Card content insets are `22.0` pt top
  and `16.0` pt leading, bottom, and trailing (`content_padding`) [measured].
  Title and supporting message copy take an extra `14.0` pt horizontal inset
  (`header_horizontal_inset`, placing leading text at `x = 30.0` pt from the
  card edge) [measured]. With `22.0` pt title line height (`Headline`, `17` pt
  SemiBold; or centred `Body`, `17` pt Regular when no message is present) and
  `20.0` pt supporting message line height (`Subheadline`, `15` pt Regular),
  `5.0` pt inter-block spacing (`content_spacing`) plus `15.0` pt extra gap
  above the action bar (`actions_top_padding`) reproduces the measured card
  heights across every tested configuration: `126.0` pt (title-only, 1 button
  row), `152.0` pt (1-line title + 1-line message), `174.0` pt (2-line title +
  1-line message), `214.0` pt (2-line title + 3-line message), and `284.0` pt
  (1-line title + 2-line message + 3 stacked buttons) [measured].
- **Action slot layout.** Up to `2` actions (`max_horizontal = 2`) share one
  full-width horizontal row of equal-width `48.0` pt tall capsule pills (`24.0`
  pt end-cap radius; `140.0` pt each on a `320.0` pt card, or `288.0` pt for a
  single action) separated by `8.0` pt (`actions_spacing`); `3` or more actions
  stack vertically at full `288.0` pt width with the same `8.0` pt vertical gap
  [measured].

#### Surfaces, scrim, shadows, and action emphasis

| Part | Presentation | Tag |
|---|---|---|
| Modal scrim | Encoded darkening `0.20` light (`(204, 204, 204)` over white, `(102, 102, 102)` over mid-grey; linear alpha `0.396`) and `0.48` dark (`(67, 67, 67)` over mid-grey; linear alpha `0.74`) | measured / fitted |
| Card surface | Regular-family glass backdrop (`RoundedRectangle(34.0)`), `Surface` colour fallback; interior `(239, 239, 239)` light / `(15–20)` dark over white / black | measured |
| Cast shadow | Gaussian falloff `Δ = [-12, -9, -6, -2]` below, `[-5, -3, -1, 0]` above, `[-8, -6, -3, -1]` left at `[2, 8, 16, 28]` pt (fitted `σ = 16.5` pt, `offset_y = 8.0` pt, opacity `0.075` alongside the glass surface's §4.10 cast shadow, RMSE `0.3` levels) | measured / fitted |
| Title & message | Title in `Foreground` (`Headline` `17` pt SemiBold when paired with a message; centred `Body` `17` pt Regular when title-only); message in `Subheadline` (`15` pt Regular), calibrated secondary tone `(108, 108, 108)` light (linear alpha `0.87`) / `(159, 159, 159)` dark (linear alpha `0.41`) | measured / fitted |
| Emphasized primary action | `ButtonStyle::BorderedProminent` `48.0` pt capsule with `AccentForeground` SemiBold label; in a 2-action destructive confirmation, `Cancel` takes the emphasized primary presentation (`emphasize_cancel_with_destructive = true`) | measured |
| Destructive action | `ButtonStyle::Bordered` `48.0` pt capsule with `Error` Medium label | measured |
| Ordinary / secondary action | `ButtonStyle::Bordered` `48.0` pt capsule with `Foreground` Medium label (also used for all stacked actions when `3+` actions include a destructive option) | measured |

## 9. Motion measurement and interaction dynamics

This section specifies the black-box frame-capture measurement method used to
derive control and material motion parameters, and records the analytical
dynamics parameters (and observability status) that govern `src/dynamics.rs`
and `src/interaction.rs`.

### 9.1 Black-box measurement method

Motion parameters are derived exclusively from rendered frame sequences of
scripted interactions — never from private symbols, internal timers, or
disassembly:

1. **Scripted stimulus.** Mount a single isolated control or glass container
   over a known high-contrast backdrop (solid black, solid white, or vertical
   saturated colour stripes) in a fixed logical viewport at `2` or `3 px/pt`.
   Inject deterministic input events (touch-down, hold, linear drag at known
   velocity, release; boolean toggle; value step; selection index change;
   popover trigger tap and dismiss tap) on a fixed timeline.
2. **Compositor-backed frame capture.** Record the full window compositor
   output at `60` fps (`16.67` ms/frame) or `48` fps (`20.83` ms/frame) in
   10-bit PQ HDR (`Display P3` / `BT.2020`) or 8-bit Display P3 PNG frame
   sequences. Raw captures remain outside the repository; only fitted numbers
   and verification checkpoints enter this document.
3. **Geometric and photometric extraction.** For every frame `k` at timestamp
   `t_k`, threshold pixel delta against the bare backdrop to extract the
   silhouette bounding box `(x(t_k), y(t_k), w(t_k), h(t_k))`, effective
   corner radius `r(t_k)`, centre trajectory `c(t_k)`, and interior / rim
   linear Display P3 luminance `Y_lin(t_k)`.
4. **Latency alignment and oscillator fitting.** Identify the first frame
   showing non-zero geometric change and subtract fixed input/compositor
   pipeline latency (`20–50` ms, excluded from the control model). Fit each
   axis to a unit-mass damped harmonic oscillator:

   ```
   y'' + 2·ζ·ω0·y' + ω0²·(y − y_target) = 0,   T_r = 2π / ω0,   k = ω0²,   c = 2·ζ·ω0
   ```

   via nonlinear least-squares over `(ω0, ζ)` and record the worst normalized
   residual and peak overshoot. Parameters that cannot be separated by
   black-box single-control captures (such as pointer-hover fades on
   touch-only devices or multi-element container attraction) are explicitly
   marked **not observable** and tagged **[chosen]**.

### 9.2 Interaction dynamics parameters (`src/interaction.rs`, `src/dynamics.rs`)

Legacy fixed-rate per-frame exponential constants (`PRESS_RATE`, `DRAG_RATE`,
`MORPH_RATE`) are superseded by continuous-time analytical springs (`Spring`
in `src/dynamics.rs`), with explicit observability accounting for each
dynamic channel:

| Channel (legacy constant) | Analytical law / parameters | Observability & Tag |
|---|---|---|
| **Press** (`PRESS_RATE`) | Press-down spring `T_r = 0.223 s, ζ = 0.650` (`ω0 = 28.2 rad/s, k = 795, c = 36.7`); release spring `T_r = 0.398 s, ζ = 0.385` (`ω0 = 15.8 rad/s, k = 250, c = 12.2`). Applied to button growth (`1 + 0.245·p`, half-axis cap `10.0 pt`), lens growth (§8.2–§8.3 `1 + 0.60·p`, §8.4 `1 + 0.15·p`, §8.7 `+36 % / +28 %`), and press illumination (§8.1). Bare interactive material growth is `1.000` (§5.5). | **fitted** (48/60 fps press captures, residual `< 1.1 %`); hover/focus fade `PRESS_DURATION = 201 ms` (`ease_out`, matching `0.22`/frame at 60 Hz) is **not observable** on touch-only captures → **chosen**. |
| **Drag** (`DRAG_RATE`) | Active jelly drag spring `T_r = 0.340 s, ζ = 0.600` (`ω0 = 18.5 rad/s, k = 341, c = 22.2`); release snap-back spring `T_r = 0.349 s, ζ = 0.450` (`ω0 = 18.0 rad/s, k = 324, c = 16.2`, `~20 %` opposite-axis rebound). Rubber-band lag `t_target = u_hat · min(12, ||Δ||·24 / (||Δ|| + 24))` pt; target area-preserving strain `ε_target = min(0.16, 0.14·tanh(||Δ||/48) + 0.12·tanh(||v||/600))` (`λ_par ∈ [0.86, 1.16]`, `λ_perp = 1 / λ_par`); anti-pinch affine lens velocity stretch `ε_v = 0.12·tanh(|v_axis|/600)` (`w_eff = w·(1 + ε_v)`, `h_eff = h/(1 + 0.65·ε_v)`). | **fitted** (60 fps button drag, slider drag, and tab glide captures); non-spring fallback `DRAG_DURATION = 152 ms` (`0.28`/frame at 60 Hz) is **chosen**. |
| **Shape / corner morph** (`MORPH_RATE`) | Trigger-to-popover morph (§8.9): open width `T_r = 0.350 s, ζ = 0.700` (`+4.6 %` overshoot), open height `T_r = 0.304 s, ζ = 0.600` (`+9.5 %` overshoot), open corner radius `T_r = 0.311 s, ζ = 0.750` (target `34.0 pt` continuous) with unified smooth-min bridge `k_morph(t) = 32·sin(π·q)` pt; dismiss width `T_r = 0.160 s, ζ = 0.850`, dismiss height `T_r = 0.240 s, ζ = 0.950` (snappy teardrop collapse). Standalone container member corner-radius morphing (`Member::controls.radii`) uses critically damped `T_r = 0.299 s, ζ = 1.000` (`ω0 = 21.0 rad/s`). | Popover morph **fitted** (60 fps menu open/dismiss captures); standalone non-popover corner-radius morph is **not observable** → **chosen**. |
| **Container neighbour attraction & merge smoothing** | Neighbour lean `û · min(18·(1 − dist/140)², 0.5·max(gap − 6, 0))` pt (`ATTRACTION_RADIUS = 140 pt`, `ATTRACTION_PEAK = 18 pt`, `ATTRACTION_GAP_MARGIN = 6 pt`, `ATTRACTION_GAP_FRACTION = 0.5`); active drag smoothing gain `DRAG_SMOOTHING_GAIN = 0.2` (growing container smoothing `30 → 36 pt`). | **not observable** in single-control captures → **chosen**. |

### 9.3 Control spring reference table

All unit-mass analytical springs used across §8 and `src/dynamics.rs`:

| Preset | `T_r` (s) | `ω0` (rad/s) | `ζ` | `k = ω0²` | `c = 2ζω0` | Tag |
|---|---|---|---|---|---|---|
| `BUTTON_PRESS` | `0.223` | `28.2` | `0.650` | `795` | `36.7` | fitted |
| `BUTTON_RELEASE` | `0.398` | `15.8` | `0.385` | `250` | `12.2` | fitted |
| `SWITCH_KNOB` | `0.299` | `21.0` | `1.000` | `441` | `42.0` | fitted |
| `SWITCH_TRACK_ON` | `0.561` | `11.2` | `1.000` | `125` | `22.4` | fitted |
| `SWITCH_TRACK_OFF` | `0.311` | `20.2` | `1.000` | `408` | `40.4` | fitted |
| `SLIDER_VALUE` | `0.403` | `15.6` | `0.790` | `243` | `24.6` | fitted |
| `SEGMENTED_PILL` / tab glide | `0.400` | `15.7` | `0.850` | `246` | `26.7` | fitted |
| `JELLY_DRAG_ACTIVE` | `0.340` | `18.5` | `0.600` | `341` | `22.2` | fitted |
| `JELLY_DRAG_RELEASE` | `0.349` | `18.0` | `0.450` | `324` | `16.2` | fitted |
| `POPOVER_PRESENT` (horiz) | `0.350` | `18.0` | `0.700` | `322` | `25.1` | fitted |
| `POPOVER_PRESENT_VERTICAL` | `0.304` | `20.7` | `0.600` | `427` | `24.8` | fitted |
| `POPOVER_DISMISS` (horiz) | `0.160` | `39.3` | `0.850` | `1542` | `66.8` | fitted |
| `POPOVER_DISMISS_VERTICAL` | `0.240` | `26.2` | `0.950` | `685` | `49.7` | fitted |
| `SHEET_PRESENT` | `0.400` | `15.7` | `0.850` | `247` | `26.7` | chosen |
| `SHEET_DISMISS` | `0.350` | `18.0` | `1.000` | `322` | `35.9` | chosen |
| `SHEET_DETENT` | `0.380` | `16.5` | `0.850` | `273` | `28.1` | chosen |
