//! Ordered, non-secret ticker defaults supplied by the operator at startup.

use algotrap_core::model::{Timeframe, ValidatedTicker};
use serde::Deserialize;
use std::{collections::HashSet, env};

const PROFILES_ENV: &str = "MARKET_AGENT_TICKER_PROFILES";
pub(super) const MAX_TIMEFRAMES: usize = Timeframe::ALL_CANONICAL.len();

#[derive(Default)]
pub struct TickerProfiles(Vec<TickerProfile>);

impl TickerProfiles {
    /// An absent environment variable means no configured ticker defaults.
    pub fn from_env() -> Result<Self, String> {
        match env::var(PROFILES_ENV) {
            Ok(input) => Self::parse(&input),
            Err(env::VarError::NotPresent) => Ok(Self::default()),
            Err(env::VarError::NotUnicode(_)) => Err(format!("{PROFILES_ENV} must be UTF-8")),
        }
    }

    fn parse(input: &str) -> Result<Self, String> {
        let profiles: Vec<TickerProfile> = serde_json::from_str(input).map_err(|_| {
            format!(
                "{PROFILES_ENV} must be a JSON array of objects with symbol, timeframes \
                 (canonical intervals), sl_percent, and tol_percent"
            )
        })?;
        for (index, profile) in profiles.iter().enumerate() {
            let TickerProfile::Entry {
                symbol,
                timeframes,
                sl_percent,
                tol_percent,
            } = profile;
            validate_timeframes(timeframes)
                .map_err(|error| format!("{PROFILES_ENV}[{index}]: {error}"))?;
            ValidatedTicker::new(symbol, *sl_percent, *tol_percent).map_err(|_| {
                format!(
                    "{PROFILES_ENV}[{index}] requires a valid ticker symbol and \
                     sl_percent and tol_percent in [0, 1]"
                )
            })?;
        }
        Ok(Self(profiles))
    }

    pub(crate) fn find(&self, symbol: &str) -> Option<(&[Timeframe], (f64, f64))> {
        // Case-insensitive, ordered symbol lookup preserving configured priority.
        self.0.iter().find_map(|profile| {
            let TickerProfile::Entry {
                symbol: configured,
                timeframes,
                sl_percent,
                tol_percent,
            } = profile;
            configured
                .eq_ignore_ascii_case(symbol)
                .then_some((timeframes.as_slice(), (*sl_percent, *tol_percent)))
        })
    }
}

// A named untagged variant accepts only objects, not positional struct sequences.
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum TickerProfile {
    Entry {
        symbol: String,
        timeframes: Vec<Timeframe>,
        sl_percent: f64,
        tol_percent: f64,
    },
}

pub(super) fn validate_timeframes(timeframes: &[Timeframe]) -> Result<(), String> {
    if !(1..=MAX_TIMEFRAMES).contains(&timeframes.len()) {
        return Err(format!(
            "timeframes must contain 1 to {MAX_TIMEFRAMES} intervals"
        ));
    }
    let mut seen = HashSet::new();
    if !timeframes.iter().all(|tf| seen.insert(tf)) {
        return Err("timeframes must be unique".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_keep_first_symbol_match_in_configuration_order() {
        let profiles = TickerProfiles::parse(
            r#"[
                {"symbol":"BTC-USDT","timeframes":["1h","4h"],"sl_percent":0.1,"tol_percent":0.2},
                {"symbol":"btc-usdt","timeframes":["1d"],"sl_percent":0.3,"tol_percent":0.4}
            ]"#,
        )
        .unwrap();
        assert_eq!(
            profiles.find("Btc-Usdt"),
            Some((&[Timeframe::H1, Timeframe::H4][..], (0.1, 0.2)))
        );
    }
}
