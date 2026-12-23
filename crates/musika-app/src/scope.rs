//! Klangsonden: Wellenform (scope) und Frequenzbild (spectrum) eines Klangfensters.

/// Länge des Wellenfensters in Sekunden.
pub const SCOPE_SECS: f64 = 0.02;
/// Fensterlänge des Frequenzbilds in Abtastwerten.
pub const SPECTRUM_LEN: usize = 4096;
/// Zahl der Spalten des Frequenzbilds (logarithmisch von 20 Hz bis 20 kHz).
pub const SPECTRUM_BINS: usize = 240;

/// Wellenform: `window` beginnt `pre` Abtastwerte vor der Marke; gerastet wird auf den ersten steigenden
/// Nulldurchgang ab Anfang des Fensters, dann folgen `len` Abtastwerte.
pub fn scope_of(window: &[f64], len: usize) -> Vec<f32> {
    let search = window.len().saturating_sub(len);
    let start = (0..search).find(|&i| window[i] < 0.0 && window[i + 1] >= 0.0).map_or(0, |i| i + 1);
    window[start..].iter().take(len).map(|v| *v as f32).collect()
}

/// Betrag über Frequenz in dB (0 dB = Sinus mit Spitze 1), 20 Hz bis 20 kHz logarithmisch, Hann-Fenster.
pub fn spectrum_of(window: &[f64], sr: f64) -> Vec<f32> {
    let n = SPECTRUM_LEN;
    let mut re: Vec<f64> = (0..n).map(|i| window.get(i).copied().unwrap_or(0.0)).collect();
    let w: Vec<f64> = (0..n).map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos()).collect();
    let wsum: f64 = w.iter().sum();
    re.iter_mut().zip(&w).for_each(|(x, w)| *x *= w);
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im);
    let mag = |k: usize| 2.0 * (re[k] * re[k] + im[k] * im[k]).sqrt() / wsum;
    (0..SPECTRUM_BINS)
        .map(|b| {
            // Spalte b deckt [f0, f1) ab; der größte Betrag darin zählt
            let f0 = 20.0 * 1000f64.powf(b as f64 / SPECTRUM_BINS as f64);
            let f1 = 20.0 * 1000f64.powf((b + 1) as f64 / SPECTRUM_BINS as f64);
            let (k0, k1) = ((f0 * n as f64 / sr).floor() as usize, (f1 * n as f64 / sr).ceil() as usize);
            let db = |m: f64| 20.0 * m.max(1e-9).log10();
            if k1 <= k0 + 1 {
                // Spalte schmaler als ein Bin: in dB zwischen den Nachbarbins mitteln
                let x = (f0 + f1) * 0.5 * n as f64 / sr;
                let (k, t) = (x.floor() as usize, x - x.floor());
                let (a, b) = (db(mag(k.min(n / 2 - 1))), db(mag((k + 1).min(n / 2 - 1))));
                return (a + (b - a) * t) as f32;
            }
            let m = (k0..=k1).filter(|&k| k < n / 2).map(mag).fold(0.0, f64::max);
            db(m) as f32
        })
        .collect()
}

/// Schnelle Fouriertransformation (Radix 2, vorhanden für Längen mit Zweierpotenz).
fn fft(re: &mut [f64], im: &mut [f64]) {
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
        let ang = -std::f64::consts::TAU / len as f64;
        let (wr, wi) = (ang.cos(), ang.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0, 0.0);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let nr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = nr;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectrum_peaks_at_the_sine_frequency_with_its_level() {
        let sr = 44100.0;
        let x: Vec<f64> = (0..SPECTRUM_LEN).map(|i| (std::f64::consts::TAU * 1000.0 * i as f64 / sr).sin()).collect();
        let s = spectrum_of(&x, sr);
        let (best, db) = s.iter().enumerate().fold((0, f32::MIN), |a, (i, v)| if *v > a.1 { (i, *v) } else { a });
        // Spalte von 1 kHz: 20 * 1000^(b/240) = 1000  =>  b = 240 * log(50) / log(1000)
        let want = (SPECTRUM_BINS as f64 * (50f64).ln() / 1000f64.ln()) as usize;
        assert!(best.abs_diff(want) <= 2, "{best} gegen {want}");
        assert!((db + 0.3).abs() < 1.5, "{db}");
    }

    #[test]
    fn scope_starts_at_a_rising_zero_crossing() {
        let sr = 44100.0;
        let x: Vec<f64> = (0..2000).map(|i| (std::f64::consts::TAU * 441.0 * (i as f64 + 7.0) / sr).sin()).collect();
        let s = scope_of(&x, 882);
        assert_eq!(s.len(), 882);
        assert!(s[0].abs() < 0.1 && s[1] > s[0]);
    }
}
