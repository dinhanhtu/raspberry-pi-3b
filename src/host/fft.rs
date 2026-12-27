// The transform behind the spectrum. Small enough to keep in-tree: no FFT crate
// has to be cross-built for the Pi.

use std::f32::consts::PI;

/// exp(-2πik/n) for k < n/2, as (cos, sin).
pub fn twiddles(n: usize) -> Vec<(f32, f32)> {
    (0..n / 2)
        .map(|k| {
            let angle = 2.0 * PI * k as f32 / n as f32;
            (angle.cos(), -angle.sin())
        })
        .collect()
}

/// The taper that keeps a tone from smearing across the bands.
pub fn hann(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / n as f32).cos())
        .collect()
}

/// In-place radix-2 transform; `re.len()` is a power of two and `twiddle` is exp(-2πik/n) for k < n/2.
pub fn fft(re: &mut [f32], im: &mut [f32], twiddle: &[(f32, f32)]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let step = n / len;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (c, s) = twiddle[k * step];
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * c - im[b] * s;
                let ti = re[b] * s + im[b] * c;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cosine of k cycles over n samples has all its energy in bin k (and its mirror).
    #[test]
    fn a_cosine_lands_in_its_bin() {
        let n = 64;
        let twiddle = twiddles(n);
        let mut re: Vec<f32> = (0..n)
            .map(|i| (2.0 * PI * 5.0 * i as f32 / n as f32).cos())
            .collect();
        let mut im = vec![0.0; n];
        fft(&mut re, &mut im, &twiddle);
        let mag: Vec<f32> = re.iter().zip(&im).map(|(r, i)| r.hypot(*i)).collect();
        assert!((mag[5] - n as f32 / 2.0).abs() < 1e-3, "{mag:?}");
        assert!(
            mag.iter()
                .enumerate()
                .all(|(k, m)| k == 5 || k == n - 5 || *m < 1e-3)
        );
    }
}
