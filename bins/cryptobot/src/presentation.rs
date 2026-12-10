//! Thin adapter calling `algotrap_core::indicators` to materialize `chartlib::InteractiveDataset`.

use algotrap_core::CoreError;
use algotrap_core::indicators::{
    GapZoneConfig, IndicatorPeriods, RiskProfile, build_chart_rows, compute_iching_forecast,
    compute_iching_trajectory, compute_indicators, extract_recent_gap_zones,
};
use algotrap_core::model::{Kline, Timeframe, ValidatedTicker};
use chartlib::{DatasetKey, InteractiveDataset, forecast_records_from_bars};

pub(crate) fn build_dataset(
    klines: &[Kline],
    timeframe: Timeframe,
    ticker: &ValidatedTicker,
    display_symbol: &str,
) -> Result<InteractiveDataset, CoreError> {
    if klines.is_empty() {
        return Err(CoreError::Validation(format!(
            "no candles available for {} {}",
            ticker.as_str(),
            timeframe
        )));
    }
    let (sl, tol) = ticker.risk_percentages();
    let risk = RiskProfile::new(sl, tol)?;
    let periods = IndicatorPeriods::default();
    let gaps = GapZoneConfig::default();

    let indicators = compute_indicators(klines, None, &periods, &gaps, Some(risk), true)?;
    let iching = compute_iching_trajectory(klines, timeframe)?;
    let last_open_ms = klines
        .last()
        .ok_or_else(|| CoreError::Validation("no candles available".into()))?
        .time;
    let forecast_bars = compute_iching_forecast(last_open_ms, timeframe, None)?;
    let forecast = forecast_records_from_bars(&forecast_bars)?;
    let decision_time_ms = last_open_ms;
    let gap_zones = extract_recent_gap_zones(klines, &indicators, decision_time_ms, gaps.max_zones);
    let records = build_chart_rows(klines, &indicators, &iching);

    Ok(InteractiveDataset {
        key: DatasetKey::new(ticker.as_str(), timeframe.as_str()),
        display_symbol: display_symbol.to_owned(),
        records,
        gap_zones,
        forecast: Some(forecast),
    })
}
