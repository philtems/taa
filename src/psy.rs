//! Long-block psychoacoustic model.
//!

use std::f64::consts::{LN_10, PI};

/// Partition width in bark.
const DELBARK: f64 = 0.34;

/// Maximum number of partition bands. A 2048-point analysis at 48 kHz needs
/// about 73 partitions at 1/3 bark, so this is larger than LAME's 64.
const MAX_PARTITIONS: usize = 128;

const LN_TO_LOG10: f64 = LN_10 / 10.0;

const TAB: [f64; 9] = [
    1.0, 0.79433, 0.63096, 0.63096, 0.63096, 0.63096, 0.63096, 0.25119, 0.11749,
];

const MASK_ADD_DELTA: [i32; 9] = [2, 2, 2, 1, 1, 1, 0, 0, -1];

const TABLE2: [f64; 10] = [
    1.33352 * 1.33352,
    1.35879 * 1.35879,
    1.38454 * 1.38454,
    1.39497 * 1.39497,
    1.40548 * 1.40548,
    1.3537 * 1.3537,
    1.30382 * 1.30382,
    1.22321 * 1.22321,
    1.14758 * 1.14758,
    1.0,
];

const MA_MAX_I1: f64 = 3.6517412725483771;
const MA_MAX_I2: f64 = 31.622776601683793;

/// Reference level of a full-scale sine, in dB SPL.
const REFERENCE_SPL: f64 = 96.0;

/// Zwicker's analytic bark scale.
fn freq2bark(freq: f64) -> f64 {
    let f = freq.max(0.0) * 0.001;
    13.0 * (0.76 * f).atan() + 3.5 * (f * f / (7.5 * 7.5)).atan()
}

/// Spreading function, normalised so that spreading a flat spectrum keeps it
/// flat.
fn s3_func(bark: f64) -> f64 {
    let mut tempx = bark;
    if tempx >= 0.0 {
        tempx *= 3.0;
    } else {
        tempx *= 1.5;
    }
    let x = if (0.5..=2.5).contains(&tempx) {
        let temp = tempx - 0.5;
        8.0 * (temp * temp - 2.0 * temp)
    } else {
        0.0
    };
    tempx += 0.474;
    let tempy = 15.811389 + 7.5 * tempx - 17.5 * (1.0 + tempx * tempx).sqrt();
    if tempy <= -60.0 {
        return 0.0;
    }
    let mut value = ((x + tempy) * LN_TO_LOG10).exp();
    value /= 0.6609193;
    value
}

/// Absolute threshold of hearing in dB SPL (Bouvigne's fit, as in LAME).
fn ath_db(freq_hz: f64) -> f64 {
    let f = (freq_hz / 1000.0).clamp(0.1, 24.0);
    3.64 * f.powf(-0.8) - 6.8 * (-0.6 * (f - 3.4).powi(2)).exp()
        + 6.0 * (-0.15 * (f - 8.7).powi(2)).exp()
        + 0.0006 * f.powi(4)
}

/// Weight that the mid/side threshold correction uses to move masking
/// between the mid and side channels (LAME's `stereo_demask`).
fn stereo_demask(freq: f64) -> f64 {
    let arg = freq2bark(freq).min(15.5) / 15.5;
    10f64.powf(1.25 * (1.0 - (PI * arg).cos()) - 2.5)
}

#[derive(Debug, Clone)]
struct Layout {
    npart: usize,
    numlines: Vec<usize>,
    bval: Vec<f64>,
    bval_width: Vec<f64>,
    bo: Vec<usize>,
    bo_weight: Vec<f64>,
}

/// Partition and band layout for one transform size.
fn init_layout(sample_rate: f64, fft_size: usize, mdct_size: usize, edges: &[usize]) -> Layout {
    let sfreq = sample_rate / fft_size as f64;
    let mut partition = vec![0usize; fft_size / 2 + 1];
    let mut numlines = Vec::with_capacity(MAX_PARTITIONS);
    let mut b_frq = vec![0.0f64; MAX_PARTITIONS + 1];
    let mut j = 0usize;
    let mut ni = 0usize;

    for i in 0..MAX_PARTITIONS {
        let bark1 = freq2bark(sfreq * j as f64);
        b_frq[i] = sfreq * j as f64;
        let mut j2 = j;
        while j2 <= fft_size / 2 && freq2bark(sfreq * j2 as f64) - bark1 < DELBARK {
            j2 += 1;
        }
        let nl = j2 - j;
        numlines.push(nl);
        ni = i + 1;
        while j < j2 && j <= fft_size / 2 {
            partition[j] = i;
            j += 1;
        }
        if j > fft_size / 2 {
            break;
        }
    }
    b_frq[ni] = sfreq * j as f64;
    let npart = ni;
    assert!(npart <= MAX_PARTITIONS, "too many partitions");

    let mut bval = vec![0.0f64; npart];
    let mut bval_width = vec![0.0f64; npart];
    let mut j = 0usize;
    for k in 0..npart {
        let w = numlines[k];
        let bark1 = freq2bark(sfreq * j as f64);
        let bark2 = freq2bark(sfreq * (j + w - 1) as f64);
        bval[k] = 0.5 * (bark1 + bark2);
        let bark1 = freq2bark(sfreq * (j as f64 - 0.5));
        let bark2 = freq2bark(sfreq * (j + w) as f64 - 0.5);
        bval_width[k] = bark2 - bark1;
        j += w;
    }

    let mdct_freq_frac = sample_rate / (2.0 * mdct_size as f64);
    let deltafreq = fft_size as f64 / (2.0 * mdct_size as f64);
    let nbands = edges.len() - 1;
    let mut bo = vec![0usize; nbands];
    let mut bo_weight = vec![0.0f64; nbands];
    for (sfb, pair) in edges.windows(2).enumerate() {
        let end = pair[1];
        let mut i2 = (0.5 + deltafreq * (end as f64 - 0.5)).floor() as isize;
        if i2 > (fft_size / 2) as isize {
            i2 = (fft_size / 2) as isize;
        }
        let i2 = i2 as usize;
        let bo_sb = partition[i2.min(fft_size / 2)];
        bo[sfb] = bo_sb;
        let f_tmp = mdct_freq_frac * end as f64;
        let lo = b_frq[bo_sb];
        let hi = b_frq[(bo_sb + 1).min(MAX_PARTITIONS)];
        let w = if hi > lo {
            ((f_tmp - lo) / (hi - lo)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        bo_weight[sfb] = w;
    }
    // The last band runs to Nyquist: give it every remaining partition.
    if nbands > 0 {
        bo[nbands - 1] = npart;
        bo_weight[nbands - 1] = 1.0;
    }

    Layout {
        npart,
        numlines,
        bval,
        bval_width,
        bo,
        bo_weight,
    }
}

/// Long-block psychoacoustic model for one sample rate and band layout.
#[derive(Debug, Clone)]
pub struct PsyConfig {
    sample_rate: u32,
    npart: usize,
    nbands: usize,
    numlines: Vec<usize>,
    s3: Vec<Vec<f64>>,
    s3ind: Vec<(usize, usize)>,
    minval: Vec<f64>,
    masking_lower: Vec<f64>,
    bo: Vec<usize>,
    bo_weight: Vec<f64>,
    ath_band: Vec<f64>,
    ath_cb: Vec<f64>,
    mld_cb: Vec<f64>,
    edges: Vec<usize>,
}

/// Per-band energy and masking threshold for one frame.
#[derive(Debug, Clone)]
pub struct PsyFrame {
    /// Band energy, in squared MDCT coefficient units.
    pub energy: Vec<f64>,
    /// Allowed noise, in squared MDCT coefficient units.
    pub threshold: Vec<f64>,
    /// A simple perceptual-entropy estimate, for debugging.
    pub pe: f64,
}

/// Partition-level intermediate result.
#[derive(Debug, Clone)]
struct PartitionAnalysis {
    eb: Vec<f64>,
    thr: Vec<f64>,
}

fn perceptual_entropy(energy: &[f64], threshold: &[f64]) -> f64 {
    energy
        .iter()
        .zip(threshold)
        .map(|(&e, &t)| {
            if e > t && t > 0.0 {
                (e / t).log2()
            } else {
                0.0
            }
        })
        .sum()
}

impl PsyConfig {
    /// Build the model for `sample_rate` and `edges`.
    pub fn new(sample_rate: u32, edges: &[usize]) -> Self {
        let layout = init_layout(sample_rate as f64, 2048, 1024, edges);
        let npart = layout.npart;
        let nbands = edges.len() - 1;

        // Spreading matrix, norm = 1 for long blocks (LAME's snr_l = 0).
        let mut s3 = vec![vec![0.0f64; npart]; npart];
        for i in 0..npart {
            for j in 0..npart {
                s3[i][j] = s3_func(layout.bval[i] - layout.bval[j]) * layout.bval_width[j];
            }
        }
        let mut s3ind = Vec::with_capacity(npart);
        for row in s3.iter() {
            let first = row.iter().position(|&v| v > 0.0).unwrap_or(0);
            let last = row
                .iter()
                .rposition(|&v| v > 0.0)
                .unwrap_or(npart.saturating_sub(1));
            s3ind.push((first, last));
        }

        // minval: an ISO MPEG-1 low-frequency masking limit (as in LAME).
        let mut minval = vec![0.0f64; npart];
        for i in 0..npart {
            let mut x = 20.0 * (layout.bval[i] / 10.0 - 1.0);
            if x > 6.0 {
                x = 30.0;
            }
            if x < 0.0 {
                x = 0.0;
            }
            if sample_rate < 44_000 {
                x = 30.0;
            }
            x -= 8.0;
            minval[i] = 10f64.powf(x / 10.0) * layout.numlines[i] as f64;
        }

        // masking_lower: LAME's VBR_q = 4 schedule.
        let mut masking_lower = vec![1.0f64; npart];
        let sk = -7.4;
        for (b, slot) in masking_lower.iter_mut().enumerate() {
            let m = (npart - b) as f64 / npart as f64;
            *slot = 10f64.powf(sk * m * 0.1);
        }

        // Absolute threshold, expressed in squared MDCT units.
        let sum_w: f64 = (0..2048)
            .map(|n| (PI / 2048.0 * (n as f64 + 0.5)).sin())
            .sum();
        let ath_ref = (32768.0 * sum_w / 2.0).powi(2);
        let mut ath_band = vec![0.0f64; nbands];
        for (b, pair) in edges.windows(2).enumerate() {
            let (start, end) = (pair[0], pair[1]);
            let mut min_level = f64::MAX;
            for k in start..end {
                let f = k as f64 * sample_rate as f64 / 2048.0;
                let level = ath_ref * 10f64.powf((ath_db(f) - REFERENCE_SPL) / 10.0);
                min_level = min_level.min(level);
            }
            ath_band[b] = min_level * (end - start) as f64;
        }

        // Per-partition ATH and stereo demasking weights (M/S correction).
        let mut ath_cb = vec![0.0f64; npart];
        let mut mld_cb = vec![0.0f64; npart];
        let bin_hz = sample_rate as f64 / 2048.0;
        let mut j = 0usize;
        for k in 0..npart {
            let nl = layout.numlines[k];
            let center = bin_hz * (j as f64 + nl as f64 / 2.0);
            mld_cb[k] = stereo_demask(center);
            let mut min_level = f64::MAX;
            for _ in 0..nl {
                let f = j as f64 * bin_hz;
                let level = ath_ref * 10f64.powf((ath_db(f) - REFERENCE_SPL) / 10.0);
                min_level = min_level.min(level);
                j += 1;
            }
            ath_cb[k] = min_level * nl as f64;
        }

        Self {
            sample_rate,
            npart,
            nbands,
            numlines: layout.numlines,
            s3,
            s3ind,
            minval,
            masking_lower,
            bo: layout.bo,
            bo_weight: layout.bo_weight,
            ath_band,
            ath_cb,
            mld_cb,
            edges: edges.to_vec(),
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn bands(&self) -> usize {
        self.nbands
    }

    pub fn edges(&self) -> &[usize] {
        &self.edges
    }

    /// Analyse one frame from its MDCT coefficients.
    pub fn analyze(&self, spectrum: &[f64]) -> PsyFrame {
        let parts = self.analyze_partitions(spectrum);
        let (energy, threshold) = self.bands_from_partitions(&parts.eb, &parts.thr);
        PsyFrame {
            pe: perceptual_entropy(&energy, &threshold),
            energy,
            threshold,
        }
    }

    /// Analyse a stereo pair. Returns the two coded-channel thresholds for the
    /// given M/S split: bands below `ms_start_band` use the corrected M/S
    /// thresholds, bands from `ms_start_band` on use L/R.
    pub fn analyze_stereo(
        &self,
        left: &[f64],
        right: &[f64],
        mid: &[f64],
        side: &[f64],
        ms_start_band: Option<u8>,
    ) -> (PsyFrame, PsyFrame) {
        let pl = self.analyze_partitions(left);
        let pr = self.analyze_partitions(right);
        let pm = self.analyze_partitions(mid);
        let ps = self.analyze_partitions(side);
        let (thr_m, thr_s) = self.ms_thresholds(&pl, &pr, &pm, &ps);

        let (eb_l, thm_l) = self.bands_from_partitions(&pl.eb, &pl.thr);
        let (eb_r, thm_r) = self.bands_from_partitions(&pr.eb, &pr.thr);
        let (eb_m, thm_m) = self.bands_from_partitions(&pm.eb, &thr_m);
        let (eb_s, thm_s) = self.bands_from_partitions(&ps.eb, &thr_s);

        let split = ms_start_band.map(usize::from).unwrap_or(0);
        let use_ms = |b: usize| ms_start_band.is_some() && b < split;

        let mut e0 = Vec::with_capacity(self.nbands);
        let mut t0 = Vec::with_capacity(self.nbands);
        let mut e1 = Vec::with_capacity(self.nbands);
        let mut t1 = Vec::with_capacity(self.nbands);
        for b in 0..self.nbands {
            let ms = use_ms(b);
            e0.push(if ms { eb_m[b] } else { eb_l[b] });
            t0.push(if ms { thm_m[b] } else { thm_l[b] });
            e1.push(if ms { eb_s[b] } else { eb_r[b] });
            t1.push(if ms { thm_s[b] } else { thm_r[b] });
        }

        (
            PsyFrame {
                pe: perceptual_entropy(&e0, &t0),
                energy: e0,
                threshold: t0,
            },
            PsyFrame {
                pe: perceptual_entropy(&e1, &t1),
                energy: e1,
                threshold: t1,
            },
        )
    }

    fn analyze_partitions(&self, spectrum: &[f64]) -> PartitionAnalysis {
        let mut power = vec![0.0f64; 1025];
        for (k, &x) in spectrum.iter().take(1024).enumerate() {
            power[k] = x * x;
        }

        let mut eb = vec![0.0f64; self.npart];
        let mut max = vec![0.0f64; self.npart];
        let mut avg = vec![0.0f64; self.npart];
        let mut j = 0usize;
        for p in 0..self.npart {
            let mut ebb = 0.0f64;
            let mut peak = 0.0f64;
            for _ in 0..self.numlines[p] {
                let e = power[j];
                ebb += e;
                if e > peak {
                    peak = e;
                }
                j += 1;
            }
            eb[p] = ebb;
            max[p] = peak;
            avg[p] = ebb / self.numlines[p] as f64;
        }

        let mask_idx = self.mask_index(&max, &avg);
        let thr = self.compute_masking(&eb, &max, &avg, &mask_idx);
        PartitionAnalysis { eb, thr }
    }

    fn bands_from_partitions(&self, eb: &[f64], thr: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let (energy, mut threshold) = self.map_to_bands(eb, thr);
        for (b, slot) in threshold.iter_mut().enumerate() {
            *slot = slot.max(self.ath_band[b]);
        }
        (energy, threshold)
    }

    /// LAME's `vbrpsy_compute_MS_thresholds`, at partition resolution.
    fn ms_thresholds(
        &self,
        pl: &PartitionAnalysis,
        pr: &PartitionAnalysis,
        pm: &PartitionAnalysis,
        ps: &PartitionAnalysis,
    ) -> (Vec<f64>, Vec<f64>) {
        let n = self.npart;
        let msfix = 3.5;
        let msfix2 = msfix * 2.0;
        let mut out_m = vec![0.0f64; n];
        let mut out_s = vec![0.0f64; n];
        for b in 0..n {
            let eb_m = pm.eb[b];
            let eb_s = ps.eb[b];
            let thm_l = pl.thr[b];
            let thm_r = pr.thr[b];
            let mut thm_m = pm.thr[b];
            let mut thm_s = ps.thr[b];

            let (mut rmid, mut rside);
            if thm_l <= 1.58 * thm_r && thm_r <= 1.58 * thm_l {
                let mld_m = self.mld_cb[b] * eb_s;
                let mld_s = self.mld_cb[b] * eb_m;
                let tmp_m = thm_s.min(mld_m);
                let tmp_s = thm_m.min(mld_s);
                rmid = thm_m.max(tmp_m);
                rside = thm_s.max(tmp_s);
            } else {
                rmid = thm_m;
                rside = thm_s;
            }

            if msfix > 0.0 {
                let ath = self.ath_cb[b];
                let tmp_l = thm_l.max(ath);
                let tmp_r = thm_r.max(ath);
                let thm_lr = tmp_l.min(tmp_r);
                thm_m = rmid.max(ath);
                thm_s = rside.max(ath);
                let thm_ms = thm_m + thm_s;
                if thm_ms > 0.0 && thm_lr * msfix2 < thm_ms {
                    let f = thm_lr * msfix2 / thm_ms;
                    thm_m *= f;
                    thm_s *= f;
                }
                rmid = thm_m.min(rmid);
                rside = thm_s.min(rside);
            }

            if rmid > eb_m {
                rmid = eb_m;
            }
            if rside > eb_s {
                rside = eb_s;
            }
            out_m[b] = rmid;
            out_s[b] = rside;
        }
        (out_m, out_s)
    }

    fn mask_index(&self, max: &[f64], avg: &[f64]) -> Vec<usize> {
        let npart = self.npart;
        let last_tab = TAB.len() - 1;
        let mut idx = vec![0usize; npart];
        let numlines = &self.numlines;

        let mut a = avg[0] + avg[1];
        if a > 0.0 {
            let m = max[0].max(max[1]);
            let denom = (numlines[0] + numlines[1] - 1) as f64;
            a = 20.0 * (m * 2.0 - a) / (a * denom);
            idx[0] = (a as isize).clamp(0, last_tab as isize) as usize;
        }
        for b in 1..npart - 1 {
            let a0 = avg[b - 1] + avg[b] + avg[b + 1];
            if a0 > 0.0 {
                let m = max[b - 1].max(max[b]).max(max[b + 1]);
                let denom = (numlines[b - 1] + numlines[b] + numlines[b + 1] - 1) as f64;
                let a = 20.0 * (m * 3.0 - a0) / (a0 * denom);
                idx[b] = (a as isize).clamp(0, last_tab as isize) as usize;
            }
        }
        let b = npart - 1;
        let a0 = avg[b - 1] + avg[b];
        if a0 > 0.0 {
            let m = max[b - 1].max(max[b]);
            let denom = (numlines[b - 1] + numlines[b] - 1) as f64;
            let a = 20.0 * (m * 2.0 - a0) / (a0 * denom);
            idx[b] = (a as isize).clamp(0, last_tab as isize) as usize;
        }
        idx
    }

    fn compute_masking(
        &self,
        eb: &[f64],
        max: &[f64],
        avg: &[f64],
        mask_idx: &[usize],
    ) -> Vec<f64> {
        let npart = self.npart;
        let mut thr = vec![0.0f64; npart];
        for b in 0..npart {
            let (kk0, kk1) = self.s3ind[b];
            let delta = MASK_ADD_DELTA[mask_idx[b]];
            let mut dd = mask_idx[kk0] as i32;
            let mut dd_n = 1i32;
            let mut ecb = self.s3[b][kk0] * eb[kk0] * TAB[mask_idx[kk0]];
            for kk in kk0 + 1..=kk1 {
                dd += mask_idx[kk] as i32;
                dd_n += 1;
                let x = self.s3[b][kk] * eb[kk] * TAB[mask_idx[kk]];
                ecb = mask_add(ecb, x, kk as isize - b as isize, delta);
            }
            let dd = ((1 + 2 * dd) / (2 * dd_n)) as usize;
            let avg_mask = TAB[dd.min(TAB.len() - 1)] * 0.5;
            ecb *= avg_mask;
            thr[b] = bound_threshold(
                ecb,
                max[b],
                self.minval[b],
                avg_mask,
                self.masking_lower[b],
                eb[b],
            )
            .max(0.0);
        }
        let _ = avg;
        thr
    }

    fn map_to_bands(&self, eb: &[f64], thr: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let mut enn = vec![0.0f64; self.nbands];
        let mut thm = vec![0.0f64; self.nbands];
        let mut b = 0usize;
        let mut en = 0.0f64;
        let mut th = 0.0f64;
        for sb in 0..self.nbands {
            let bo_sb = self.bo[sb].min(self.npart);
            while b < bo_sb {
                en += eb[b];
                th += thr[b];
                b += 1;
            }
            if b >= self.npart {
                enn[sb] = en;
                thm[sb] = th;
                break;
            }
            let w_curr = self.bo_weight[sb];
            let w_next = 1.0 - w_curr;
            en += w_curr * eb[b];
            th += w_curr * thr[b];
            enn[sb] = en;
            thm[sb] = th;
            en = w_next * eb[b];
            th = w_next * thr[b];
            b += 1;
        }
        (enn, thm)
    }
}

/// Non-linear addition of two maskers (Shibata, 2000).
fn mask_add(m1: f64, m2: f64, distance: isize, delta: i32) -> f64 {
    let m1 = m1.max(0.0);
    let m2 = m2.max(0.0);
    if m1 <= 0.0 {
        return m2;
    }
    if m2 <= 0.0 {
        return m1;
    }
    let ratio = if m2 > m1 { m2 / m1 } else { m1 / m2 };
    if distance.unsigned_abs() as i32 <= delta {
        if ratio >= MA_MAX_I1 {
            return m1 + m2;
        }
        let i = ((ratio.log10() * 16.0) as usize).min(TABLE2.len() - 1);
        return (m1 + m2) * TABLE2[i];
    }
    if ratio < MA_MAX_I2 {
        return m1 + m2;
    }
    m1.max(m2)
}

/// Two limits on the masking threshold (LAME's `bound_threshold`).
fn bound_threshold(
    thr: f64,
    max: f64,
    minval: f64,
    avg_mask: f64,
    masking_lower: f64,
    eb: f64,
) -> f64 {
    let mut thr = thr;
    let x = max * minval * avg_mask;
    if thr > x {
        thr = x;
    }
    if masking_lower > 1.0 {
        thr *= masking_lower;
    }
    if thr > eb {
        thr = eb;
    }
    if masking_lower < 1.0 {
        thr *= masking_lower;
    }
    thr
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGES_44100: [usize; 50] = [
        0, 3, 5, 8, 10, 12, 15, 17, 20, 23, 25, 28, 31, 34, 37, 40, 44, 47, 51, 55, 60, 64, 69, 75,
        80, 87, 94, 101, 110, 119, 130, 141, 154, 168, 183, 200, 219, 238, 260, 283, 308, 336, 367,
        403, 445, 496, 562, 652, 788, 1024,
    ];

    #[test]
    fn layout_covers_the_spectrum() {
        let config = PsyConfig::new(44_100, &EDGES_44100);
        let sum: usize = config.numlines.iter().sum();
        assert_eq!(sum, 1025);
        assert_eq!(config.bo.len(), 49);
        assert_eq!(config.ath_band.len(), 49);
    }

    #[test]
    fn silence_gives_the_absolute_threshold() {
        let config = PsyConfig::new(44_100, &EDGES_44100);
        let spectrum = vec![0.0f64; 1024];
        let frame = config.analyze(&spectrum);
        assert!(frame.energy.iter().all(|&e| e == 0.0));
        for b in 0..frame.threshold.len() {
            assert!(frame.threshold[b] > 0.0, "band {b}");
            assert!((frame.threshold[b] - config.ath_band[b]).abs() < 1e-12);
        }
    }

    #[test]
    fn energy_mapping_preserves_total_energy() {
        let config = PsyConfig::new(44_100, &EDGES_44100);
        let spectrum: Vec<f64> = (0..1024)
            .map(|k| ((k as f64 * 0.037).sin() * 1000.0).powi(2).sqrt())
            .collect();
        let total: f64 = spectrum.iter().map(|x| x * x).sum();
        let frame = config.analyze(&spectrum);
        let mapped: f64 = frame.energy.iter().sum();
        assert!((total - mapped).abs() < total * 1e-9, "{total} vs {mapped}");
    }

    #[test]
    fn a_tone_raises_the_threshold_near_its_band() {
        let config = PsyConfig::new(44_100, &EDGES_44100);
        let mut spectrum = vec![0.0f64; 1024];
        let bin = 100; // ~4.3 kHz
        spectrum[bin] = 1.0e6;
        let frame = config.analyze(&spectrum);
        let tone_band = config
            .edges
            .windows(2)
            .position(|w| bin >= w[0] && bin < w[1])
            .expect("band");
        let far_band = 0;
        assert!(
            frame.threshold[tone_band] > frame.threshold[far_band] * 10.0,
            "tone {} vs far {}",
            frame.threshold[tone_band],
            frame.threshold[far_band]
        );
    }

    const EDGES_48000: [usize; 50] = [
        0, 3, 5, 7, 9, 12, 14, 16, 19, 21, 24, 26, 29, 32, 34, 37, 41, 44, 47, 51, 55, 60, 64, 69,
        75, 81, 87, 94, 102, 111, 121, 131, 143, 156, 171, 187, 204, 223, 243, 265, 288, 315, 344,
        378, 419, 469, 533, 624, 765, 1024,
    ];

    #[test]
    fn rates_are_supported() {
        for (fs, edges) in [(44_100u32, &EDGES_44100[..]), (48_000u32, &EDGES_48000[..])] {
            let config = PsyConfig::new(fs, edges);
            assert_eq!(config.bands(), 49);
            assert_eq!(config.numlines.iter().sum::<usize>(), 1025);
            assert!(config.ath_band.iter().all(|&t| t > 0.0));
        }
    }

    #[test]
    fn stereo_thresholds_are_positive_and_finite() {
        let config = PsyConfig::new(44_100, &EDGES_44100);
        let mut left = vec![0.0f64; 1024];
        let mut right = vec![0.0f64; 1024];
        left[100] = 1.0e6;
        right[100] = 9.0e5;
        let mut mid = vec![0.0f64; 1024];
        let mut side = vec![0.0f64; 1024];
        for k in 0..1024 {
            mid[k] = (left[k] + right[k]) * std::f64::consts::FRAC_1_SQRT_2;
            side[k] = (left[k] - right[k]) * std::f64::consts::FRAC_1_SQRT_2;
        }
        for ms in [None, Some(0), Some(24), Some(49)] {
            let (p0, p1) = config.analyze_stereo(&left, &right, &mid, &side, ms);
            assert_eq!(p0.energy.len(), config.bands());
            for frame in [&p0, &p1] {
                for b in 0..config.bands() {
                    assert!(frame.threshold[b] > 0.0, "ms={ms:?} band={b}");
                    assert!(frame.threshold[b].is_finite());
                }
            }
        }
    }
}
