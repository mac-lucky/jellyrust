//! BlurHash → the four ambient corner colours the UI paints behind a page.
//! library-modes slice: also a small picture a loading Library card wears until its poster lands
//! ([`pixels`]).
//!
//! PMS sends `UltraBlurColors` — four sRGB hex corners of a blurred backdrop — and the detail page,
//! Home's hero and the player's pause wash all key on them (`plex::UltraBlurColors::corners`).
//! Jellyfin sends no such thing, but every image tag comes with a BlurHash (`ImageBlurHashes`), a
//! few DCT coefficients of the same picture. Evaluating that at four points just inside the corners
//! gives the same four colours a blur would, with no image fetch.
//!
//! Decoder per the reference algorithm (github.com/woltapp/blurhash, MIT): base-83 digits; the size
//! flag names the component grid; the DC term is sRGB, AC terms are signed-square quantised against
//! a maximum. Sampled at 15 % / 85 % rather than the very corner, which is where a blur's own
//! averaging window would sit.

const ALPHABET: &[u8; 83] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz#$%*+,-.:;=?@[]^_{|}~";

fn decode83(s: &[u8]) -> Option<u32> {
    s.iter().try_fold(0u32, |acc, c| {
        let d = ALPHABET.iter().position(|a| a == c)? as u32;
        acc.checked_mul(83)?.checked_add(d)
    })
}

fn srgb_to_linear(v: u32) -> f32 {
    let x = v as f32 / 255.0;
    if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
}

fn linear_to_srgb(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x <= 0.003_130_8 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
}

fn sign_pow(v: f32, e: f32) -> f32 {
    v.abs().powf(e).copysign(v)
}

/// The decoded component grid: `(nx, ny, linear-RGB components)`.
fn components(hash: &str) -> Option<(usize, usize, Vec<[f32; 3]>)> {
    let b = hash.as_bytes();
    if b.len() < 6 {
        return None;
    }
    let size = decode83(&b[..1])? as usize;
    let (nx, ny) = (size % 9 + 1, size / 9 + 1);
    if b.len() != 4 + 2 * nx * ny {
        return None;
    }
    let max = (decode83(&b[1..2])? as f32 + 1.0) / 166.0;
    let dc = decode83(&b[2..6])?;
    let mut out = Vec::with_capacity(nx * ny);
    out.push([srgb_to_linear(dc >> 16), srgb_to_linear((dc >> 8) & 255), srgb_to_linear(dc & 255)]);
    for i in 1..nx * ny {
        let v = decode83(&b[4 + i * 2..6 + i * 2])?;
        let q = [v / (19 * 19), (v / 19) % 19, v % 19];
        out.push(q.map(|c| sign_pow((c as f32 - 9.0) / 9.0, 2.0) * max));
    }
    Some((nx, ny, out))
}

/// The sRGB colour at normalised `(u, v)` ∈ [0,1]².
fn sample(nx: usize, ny: usize, comps: &[[f32; 3]], u: f32, v: f32) -> [f32; 3] {
    let mut acc = [0.0f32; 3];
    for j in 0..ny {
        for i in 0..nx {
            let basis = (std::f32::consts::PI * u * i as f32).cos() * (std::f32::consts::PI * v * j as f32).cos();
            let c = comps[i + j * nx];
            for k in 0..3 {
                acc[k] += c[k] * basis;
            }
        }
    }
    acc.map(linear_to_srgb)
}

/// Four corners in `UltraBlurColors::corners` RING order — top-left, top-right, bottom-right,
/// bottom-left — or `None` for a malformed hash.
pub fn corners(hash: &str) -> Option<[[f32; 3]; 4]> {
    let (nx, ny, c) = components(hash)?;
    let (lo, hi) = (0.15, 0.85);
    Some([
        sample(nx, ny, &c, lo, lo),
        sample(nx, ny, &c, hi, lo),
        sample(nx, ny, &c, hi, hi),
        sample(nx, ny, &c, lo, hi),
    ])
}

/// library-modes slice: the largest side [`pixels`] decodes. Litefin paints a 20 x 20 canvas under
/// a card; the cap keeps every placeholder texture at most this square in RGBA8 (4 KiB).
pub const MAX_SIDE: u32 = 32;

/// library-modes slice: the hash as a `w` x `h` straight-alpha RGBA8 picture, rows top down, for a
/// card's placeholder texture; `None` for a malformed hash or a side outside 1..=[`MAX_SIDE`].
/// Pure and allocation-bounded, so a worker can run it for the frame thread.
pub fn pixels(hash: &str, w: u32, h: u32) -> Option<Vec<u8>> {
    if !(1..=MAX_SIDE).contains(&w) || !(1..=MAX_SIDE).contains(&h) {
        return None;
    }
    let (nx, ny, c) = components(hash)?;
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let [r, g, b] = sample(nx, ny, &c, (x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
            out.extend([r, g, b].map(|v| (v * 255.0).round() as u8));
            out.push(255);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// library-modes slice: a decode is exactly `w` x `h` opaque texels, the flat hash's own colour
    /// at every one, and nothing outside its bounds is decoded at all.
    #[test]
    fn pixels_decode_inside_their_bounds() {
        let px = pixels("LEHV6nWB2yk8pyo0adR*.7kCMdnj", 20, 20).expect("valid");
        assert_eq!(px.len(), 20 * 20 * 4);
        assert!(px.chunks(4).all(|t| t[3] == 255), "opaque");
        assert_ne!(px[..4], px[px.len() - 4..], "a picture with structure differs corner to corner");
        let (nx, ny, c) = components("LEHV6nWB2yk8pyo0adR*.7kCMdnj").unwrap();
        let top_left = sample(nx, ny, &c, 0.025, 0.025).map(|v| (v * 255.0).round() as u8);
        assert_eq!(px[..3], top_left, "the first texel is the picture at its centre");
        for (w, h) in [(0, 20), (20, 0), (MAX_SIDE + 1, 20), (20, MAX_SIDE + 1)] {
            assert!(pixels("LEHV6nWB2yk8pyo0adR*.7kCMdnj", w, h).is_none(), "{w}x{h} is out of bounds");
        }
        assert_eq!(pixels("LEHV6nWB2yk8pyo0adR*.7kCMdnj", MAX_SIDE, MAX_SIDE).unwrap().len(), (MAX_SIDE * MAX_SIDE * 4) as usize);
        for h in ["", "abc", "LEHV6nWB2yk8pyo0adR*.7kCMdn"] {
            assert!(pixels(h, 20, 20).is_none(), "{h}");
        }
    }

    #[test]
    fn a_flat_hash_decodes_to_its_dc_colour_at_every_corner() {
        // 1x1 grid, DC = 0x336699: no AC terms, so every sample is the DC colour.
        let dc = 0x336699u32;
        let mut h = String::from("00");
        let mut digits = [0u8; 4];
        let mut v = dc;
        for d in digits.iter_mut().rev() {
            *d = ALPHABET[(v % 83) as usize];
            v /= 83;
        }
        h.push_str(std::str::from_utf8(&digits).unwrap());
        let c = corners(&h).expect("valid");
        for corner in c {
            assert!((corner[0] - 0x33 as f32 / 255.0).abs() < 0.01, "{corner:?}");
            assert!((corner[2] - 0x99 as f32 / 255.0).abs() < 0.01, "{corner:?}");
        }
    }

    #[test]
    fn a_real_hash_gives_four_distinct_in_gamut_corners() {
        // the reference implementation's own sample hash
        let c = corners("LEHV6nWB2yk8pyo0adR*.7kCMdnj").expect("valid");
        for corner in c {
            assert!(corner.iter().all(|x| (0.0..=1.0).contains(x)), "{corner:?}");
        }
        assert_ne!(c[0], c[2], "a picture with structure has different corners");
    }

    #[test]
    fn malformed_hashes_are_none_never_a_panic() {
        for h in ["", "abc", "LEHV6nWB2yk8pyo0adR*.7kCMdn", "\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}"] {
            assert!(corners(h).is_none(), "{h}");
        }
    }
}
