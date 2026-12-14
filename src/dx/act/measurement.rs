// The phone's finished take, checked before the host records it (CT-004).
//
// The client has already found the chirp pairs, so no samples cross the wire;
// the server's part is to not trust the summary it was sent. It recomputes the
// median from the pairs and refuses a take whose claim disagrees, so a broken
// client cannot write a delay nobody measured.

use serde::Deserialize;

use crate::host::calib;

/// How far the client's median may sit from the recomputed one. Both are the
/// same arithmetic on the same numbers; the slack covers an `f32` that went
/// through a JSON round trip, not a different answer.
const MEDIAN_SLACK_MS: f32 = 1.0;

#[derive(Debug, Deserialize)]
pub struct Take {
    /// The speaker whose on/off was soloed while this recording was made.
    pub label: String,
    /// The rate the client decoded at: one of `calib::RATES`.
    pub rate: u32,
    /// Arrival in ms of the wired copy and then the speaker's, one pair per chirp.
    pub pairs: Vec<[f32; 2]>,
    /// The client's median of each pair's gap.
    pub delta_ms: f32,
}

impl Take {
    /// The median gap of the take, once its shape and its claim hold up.
    pub fn median(&self) -> Result<f32, String> {
        if !calib::RATES.contains(&self.rate) {
            return Err(format!("unsupported recording rate {}", self.rate));
        }
        if self.pairs.is_empty() {
            return Err("the take found no chirp pair".to_string());
        }
        if self.pairs.iter().flatten().any(|time| !time.is_finite()) {
            return Err("an arrival time is not a number".to_string());
        }
        if self.pairs.windows(2).any(|two| two[1][0] <= two[0][0]) {
            return Err("the chirp pairs are not in the order they were heard".to_string());
        }
        let mut gaps: Vec<f32> = self.pairs.iter().map(|pair| pair[1] - pair[0]).collect();
        gaps.sort_by(f32::total_cmp);
        // The median of every chirp in the take: one missed copy or one
        // reflection cannot drag the delay with it.
        let median = gaps[gaps.len() / 2];
        if !self.delta_ms.is_finite() || (median - self.delta_ms).abs() > MEDIAN_SLACK_MS {
            return Err(format!(
                "the median gap is {median:.1} ms, not the {} ms sent",
                self.delta_ms
            ));
        }
        Ok(median)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take(pairs: &[[f32; 2]], delta_ms: f32) -> Take {
        Take {
            label: "HOCO".into(),
            rate: 4_000,
            pairs: pairs.to_vec(),
            delta_ms,
        }
    }

    #[test]
    fn the_median_is_taken_from_the_pairs() {
        // Gaps 500, 520 and 900: the odd one out (a reflection) is not the answer.
        let pairs = [[120.0, 620.0], [1250.0, 1770.0], [2400.0, 3300.0]];
        assert_eq!(take(&pairs, 520.0).median(), Ok(520.0));
    }

    #[test]
    fn a_claim_that_is_not_the_median_is_refused() {
        let pairs = [[120.0, 640.0], [1250.0, 1770.0]];
        let err = take(&pairs, 1000.0).median().unwrap_err();
        assert!(
            err.contains("520"),
            "the refusal does not name the median: {err}"
        );
        // Within the slack is the same number through a JSON round trip.
        assert!(take(&pairs, 520.9).median().is_ok());
        assert!(take(&pairs, 521.5).median().is_err());
        assert!(take(&pairs, f32::NAN).median().is_err());
    }

    #[test]
    fn a_take_that_is_not_a_take_is_refused() {
        assert!(take(&[], 0.0).median().is_err());
        let backwards = [[1250.0, 1770.0], [120.0, 640.0]];
        assert!(take(&backwards, 520.0).median().is_err());
        let not_a_number = [[f32::NAN, 640.0]];
        assert!(take(&not_a_number, 520.0).median().is_err());
        let mut odd_rate = take(&[[120.0, 640.0]], 520.0);
        odd_rate.rate = 44_100;
        assert!(odd_rate.median().is_err());
    }
}
