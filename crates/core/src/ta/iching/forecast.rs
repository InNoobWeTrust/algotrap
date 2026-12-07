//! Pure materialization of scheduled I-Ching bars, rendered pane values, and cycle shift summaries.

use crate::CoreResult;

use super::catalog::hexagram_meta;
use super::ti_yong::enrich_signal;
use super::trajectory::{IchingBarTrajectory, iching_bar_trajectory};
use super::types::IchingSignal;

/// One scheduled half-open bar with its I-Ching cast trajectory.
#[derive(Debug, Clone, PartialEq)]
pub struct IchingForecastBar {
    pub bar_open_ms: i64,
    pub bar_close_ms: i64,
    pub trajectory: IchingBarTrajectory,
}

/// The five values rendered in the I-Ching pane for one bar.
#[derive(Debug, Clone, PartialEq)]
pub struct IchingRenderedPane3Values {
    pub original: f64,
    pub transformed: f64,
    pub mutual_high: f64,
    pub mutual_low: f64,
    pub mutual_mean: f64,
}

/// First upcoming hexagram shift in a forward I-Ching horizon.
#[derive(Debug, Clone, PartialEq)]
pub struct IchingNextShift {
    pub bars_ahead: usize,
    pub bar_open_ms: i64,
    pub hexagram_q: u8,
    pub energy: f64,
    pub label: String,
    pub compact_label: String,
}

impl IchingForecastBar {
    /// Returns the five plotted I-Ching pane values derived from this bar's trajectory.
    pub fn rendered_pane3_values(&self) -> IchingRenderedPane3Values {
        let t = &self.trajectory;
        IchingRenderedPane3Values {
            original: (t.energy_open + t.energy_high + t.energy_low + t.energy_close) / 4.0,
            transformed: t.transformed_close,
            mutual_high: t.mutual_high,
            mutual_low: t.mutual_low,
            mutual_mean: t.mutual_mean,
        }
    }
}

/// Computes trajectories for the supplied half-open intervals in input order.
pub fn materialize_iching_forecast(bars: &[(i64, i64)]) -> CoreResult<Vec<IchingForecastBar>> {
    bars.iter()
        .map(|&(bar_open_ms, bar_close_ms)| {
            Ok(IchingForecastBar {
                bar_open_ms,
                bar_close_ms,
                trajectory: iching_bar_trajectory(bar_open_ms, bar_close_ms)?,
            })
        })
        .collect()
}

/// Finds the first bar in `forecast` whose terminal Original hexagram differs from `current_terminal_q`.
pub fn find_next_cycle_shift(
    current_terminal_q: u8,
    forecast: &[IchingForecastBar],
) -> CoreResult<Option<IchingNextShift>> {
    for (idx, bar) in forecast.iter().enumerate() {
        let q = bar.trajectory.terminal_cast.original.hexagram();
        if q != current_terminal_q {
            let meta = hexagram_meta(q)?;
            return Ok(Some(IchingNextShift {
                bars_ahead: idx + 1,
                bar_open_ms: bar.bar_open_ms,
                hexagram_q: q,
                energy: bar.trajectory.terminal_cast.original.energy(),
                label: meta.short_label(),
                compact_label: meta.compact_label(),
            }));
        }
    }
    Ok(None)
}

/// Formats a crisp one-line summary of the terminal I-Ching cast and optional next horizon shift.
pub fn format_cycle_summary(
    terminal: IchingSignal,
    next_shift: Option<&IchingNextShift>,
) -> CoreResult<String> {
    let reading = enrich_signal(terminal)?;
    let orig = hexagram_meta(terminal.original.hexagram())?;
    let mut summary = format!(
        "{} ({:+.1})",
        orig.compact_label(),
        terminal.original.energy()
    );
    if let Some(trans) = terminal.transformed {
        let trans_meta = hexagram_meta(trans.hexagram())?;
        summary.push_str(&format!(" → {}", trans_meta.compact_label()));
    }
    if let (Some(ml), Some(ti_yong)) = (terminal.moving_line, reading.ti_yong.as_ref()) {
        summary.push_str(&format!(
            " · L{} {}",
            ml,
            ti_yong.original_relation.chinese()
        ));
    }
    if let Some(shift) = next_shift {
        summary.push_str(&format!(
            " · next +{}b {} ({:+.1})",
            shift.bars_ahead, shift.compact_label, shift.energy
        ));
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    #[test]
    fn materializes_forecast_finds_shift_and_formats_summary() {
        let start = Utc
            .with_ymd_and_hms(2024, 2, 10, 0, 0, 0)
            .unwrap()
            .timestamp_millis();
        let step = 4 * 3_600_000;
        let intervals: Vec<(i64, i64)> = (0..5)
            .map(|i| (start + i * step, start + (i + 1) * step))
            .collect();
        let bars = materialize_iching_forecast(&intervals).unwrap();
        assert_eq!(bars.len(), 5);
        let first_q = bars[0].trajectory.terminal_cast.original.hexagram();
        let shift = find_next_cycle_shift(first_q, &bars[1..]).unwrap();
        assert!(shift.is_some());
        let summary =
            format_cycle_summary(bars[0].trajectory.terminal_cast, shift.as_ref()).unwrap();
        assert!(summary.contains("→"));
        assert!(summary.contains("next +"));
    }
}
