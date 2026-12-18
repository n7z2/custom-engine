//! A light's Warmth: the colour of something glowing at a temperature in
//! kelvin, from a candle's orange to the blue of a cold sky, for believable
//! lamps at once. Unreal: a light's Temperature, used with Use Temperature.

use bevy::prelude::*;

/// Warmth that gives white, and every light's until set: daylight (D65), as
/// Unreal's 6500 K.
pub const WHITE_WARMTH: f32 = 6500.0;
/// The lowest Warmth, in kelvin: deep orange, below a candle's 1900 K.
pub const LEAST_WARMTH: f32 = 1000.0;
/// The highest Warmth, in kelvin: a clear sky's blue.
pub const MOST_WARMTH: f32 = 15000.0;

/// A Warmth kept in range; something that isn't a number is white's.
pub(crate) fn clamp_warmth(kelvin: f32) -> f32 {
    if kelvin.is_nan() {
        WHITE_WARMTH
    } else {
        kelvin.clamp(LEAST_WARMTH, MOST_WARMTH)
    }
}

/// Linear sRGB of a black body at `kelvin` (1000 to 15000), as bright as Y = 1:
/// its place on the Planckian locus from Krystek's approximation (CIE 1960 u, v),
/// then CIE XYZ to linear sRGB. Below 0 (no blue, deep orange) counts as 0.
fn black_body(kelvin: f32) -> [f64; 3] {
    let t = f64::from(kelvin);
    let u = (0.860_117_757 + 1.541_182_54e-4 * t + 1.286_412_12e-7 * t * t) / (1.0 + 8.424_202_35e-4 * t + 7.081_451_63e-7 * t * t);
    let v = (0.317_398_726 + 4.228_062_45e-5 * t + 4.204_816_91e-8 * t * t) / (1.0 - 2.897_418_16e-5 * t + 1.614_560_53e-7 * t * t);
    let d = 2.0 * u - 8.0 * v + 4.0;
    let (x, y) = (3.0 * u / d, 2.0 * v / d);
    let (big_x, big_y, big_z) = (x / y, 1.0, (1.0 - x - y) / y);
    [
        3.240_454_2 * big_x - 1.537_138_5 * big_y - 0.498_531_4 * big_z,
        -0.969_266_0 * big_x + 1.876_010_8 * big_y + 0.041_556_0 * big_z,
        0.055_643_4 * big_x - 0.204_025_9 * big_y + 1.057_225_2 * big_z,
    ]
    .map(|c| c.max(0.0))
}

/// The colour of `kelvin` (kept in range) as a light's colour, linear: white at
/// [`WHITE_WARMTH`], and always as bright as white (luminance 1), so a warmer
/// or colder lamp keeps its Brightness.
pub(crate) fn warmth_colour(kelvin: f32) -> Vec3 {
    let (colour, white) = (black_body(clamp_warmth(kelvin)), black_body(WHITE_WARMTH));
    let [r, g, b] = [0, 1, 2].map(|i| colour[i] / white[i]);
    let luminance = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    (Vec3::new(r as f32, g as f32, b as f32) / luminance as f32).max(Vec3::ZERO)
}

/// The colour a light shines: its own `colour`, times its Warmth's colour when
/// `from_warmth` is on (else `colour` itself, unchanged). Unreal: Light Color
/// times the Temperature's colour.
pub(crate) fn shining_colour(colour: Color, kelvin: f32, from_warmth: bool) -> Color {
    if !from_warmth {
        return colour;
    }
    let (own, warmth) = (colour.to_linear(), warmth_colour(kelvin));
    Color::LinearRgba(LinearRgba::new(own.red * warmth.x, own.green * warmth.y, own.blue * warmth.z, own.alpha))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warmths_go_from_orange_to_blue_as_bright_as_white() {
        assert!(warmth_colour(WHITE_WARMTH).abs_diff_eq(Vec3::ONE, 1e-5), "{}", warmth_colour(WHITE_WARMTH));
        let candle = warmth_colour(1900.0);
        assert!(candle.x > 1.3 && candle.y < 1.0 && candle.z < 0.3, "a candle's orange: {candle}");
        let bulb = warmth_colour(2700.0);
        assert!(bulb.x > bulb.y && bulb.y > bulb.z && bulb.z > candle.z, "an old bulb: {bulb}");
        let moon = warmth_colour(8000.0);
        assert!(moon.z > moon.y && moon.y > moon.x, "moonlight's blue: {moon}");
        let mut last = f32::INFINITY;
        for kelvin in (1000..=15000).step_by(250) {
            let c = warmth_colour(kelvin as f32);
            let luminance = 0.2126 * c.x + 0.7152 * c.y + 0.0722 * c.z;
            assert!((luminance - 1.0).abs() < 1e-4 && c.min_element() >= 0.0, "{kelvin}: {c}");
            assert!(c.x / c.z.max(1e-6) < last, "bluer as it gets hotter: {kelvin}");
            last = c.x / c.z.max(1e-6);
        }
        assert_eq!(warmth_colour(500.0), warmth_colour(LEAST_WARMTH), "kept in range");
        assert_eq!(warmth_colour(f32::NAN), warmth_colour(WHITE_WARMTH), "not a number is white");
        assert_eq!((clamp_warmth(1e9), clamp_warmth(-3.0)), (MOST_WARMTH, LEAST_WARMTH));
    }

    #[test]
    fn a_light_shines_its_own_colour_unless_from_warmth() {
        let colour = Color::srgb(0.2, 0.6, 1.0);
        assert_eq!(shining_colour(colour, 1900.0, false), colour, "unchanged, to the bit");
        let white = shining_colour(colour, WHITE_WARMTH, true).to_linear();
        let own = colour.to_linear();
        assert!((white.red - own.red).abs() < 1e-5 && (white.blue - own.blue).abs() < 1e-5, "{white:?}");
        let warm = shining_colour(Color::WHITE, 2700.0, true).to_linear();
        assert_eq!(Vec3::new(warm.red, warm.green, warm.blue), warmth_colour(2700.0), "white times the warmth's");
    }
}
