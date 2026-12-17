pub type Rgb = [f64; 3];
pub type Lab = [f64; 3];

pub fn parse(hex: &str) -> Option<Rgb> {
    if !super::is_hex(hex) {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    Some([
        f64::from(channel(1)?) / 255.0,
        f64::from(channel(3)?) / 255.0,
        f64::from(channel(5)?) / 255.0,
    ])
}

pub fn hex(rgb: Rgb) -> String {
    rgb.iter()
        .map(|c| format!("{:02x}", (c.clamp(0.0, 1.0) * 255.0).round() as u8))
        .fold(String::from("#"), |out, part| out + &part)
}

fn linear(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn gamma(v: f64) -> f64 {
    if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

const EPSILON: f64 = 216.0 / 24389.0;
const KAPPA: f64 = 24389.0 / 27.0;
const WHITE: [f64; 3] = [0.95047, 1.0, 1.08883];

pub fn to_lab(rgb: Rgb) -> Lab {
    let [r, g, b] = rgb.map(linear);
    let xyz = [
        (0.412_456_4 * r + 0.357_576_1 * g + 0.180_437_5 * b) / WHITE[0],
        0.212_672_9 * r + 0.715_152_2 * g + 0.072_175 * b,
        (0.019_333_9 * r + 0.119_192 * g + 0.950_304_1 * b) / WHITE[2],
    ];
    let f = |t: f64| {
        if t > EPSILON {
            t.cbrt()
        } else {
            (KAPPA * t + 16.0) / 116.0
        }
    };
    let [fx, fy, fz] = xyz.map(f);
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

pub fn from_lab(lab: Lab) -> Rgb {
    let [l, a, b] = lab;
    let fy = (l + 16.0) / 116.0;
    let fx = fy + a / 500.0;
    let fz = fy - b / 200.0;
    let inverse = |t: f64| {
        if t.powi(3) > EPSILON {
            t.powi(3)
        } else {
            (116.0 * t - 16.0) / KAPPA
        }
    };
    let (x, y, z) = (inverse(fx) * WHITE[0], inverse(fy), inverse(fz) * WHITE[2]);
    [
        3.240_454_2 * x - 1.537_138_5 * y - 0.498_531_4 * z,
        -0.969_266 * x + 1.876_010_8 * y + 0.041_556 * z,
        0.055_643_4 * x - 0.204_025_9 * y + 1.057_225_2 * z,
    ]
    .map(|v| gamma(v.clamp(0.0, 1.0)))
}

pub fn lerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

pub fn mix_lab(from: Rgb, to: Rgb, t: f64) -> Rgb {
    from_lab(lerp(to_lab(from), to_lab(to), t))
}

pub fn mix_srgb(from: Rgb, to: Rgb, t: f64) -> Rgb {
    lerp(from, to, t)
}

pub fn luminance(rgb: Rgb) -> f64 {
    let [r, g, b] = rgb.map(linear);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

pub fn delta_e(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (to_lab(a), to_lab(b));
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

pub fn chroma(rgb: Rgb) -> f64 {
    let [_, a, b] = to_lab(rgb);
    a.hypot(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lab_round_trips_and_contrast_matches_wcag() {
        let blue = parse("#2b4fc4").unwrap();
        assert_eq!(hex(from_lab(to_lab(blue))), "#2b4fc4");
        let (black, white) = (parse("#000000").unwrap(), parse("#ffffff").unwrap());
        assert!((contrast(black, white) - 21.0).abs() < 1e-9);
        assert_eq!(hex(mix_srgb(black, white, 0.5)), "#808080");
    }
}
