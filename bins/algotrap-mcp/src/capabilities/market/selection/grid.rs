//! Observed fixed-step parent slots, independent of their candle occupancy.

use super::time::{Span, fixed_ms, moment, render};
use crate::capabilities::market::candles::CandleBatch;
use algotrap_core::model::Timeframe;
use serde::Serialize;

pub(super) struct Grid {
    parent: Span,
    oldest: Option<i64>,
    first: i64,
    step: i64,
    slots: usize,
    pub(super) eligible: usize,
}

#[derive(Debug, Serialize)]
pub(super) struct Coverage {
    phase: &'static str,
    slots: usize,
    eligible_slots: usize,
    missing: Vec<Missing>,
    uncovered_edges: Vec<Span>,
}

#[derive(Debug, Serialize)]
struct Missing {
    open_utc: String,
    reason: &'static str,
}

impl Grid {
    pub(super) fn new(
        parent: Span,
        tf: Timeframe,
        batch: &CandleBatch,
        include_forming: bool,
    ) -> Result<Self, &'static str> {
        let step = fixed_ms(tf).ok_or("parent grid requires a fixed child interval")?;
        let oldest = batch.bars.first().map(|bar| bar.time);
        let open = parent.open.timestamp_millis();
        let close = parent.close.timestamp_millis();
        let phase = oldest.unwrap_or(open).rem_euclid(step);
        if batch
            .bars
            .iter()
            .any(|bar| bar.time.rem_euclid(step) != phase)
        {
            return Err("inconsistent child phase makes parent alignment ambiguous");
        }
        // All endpoints and the snapshot clock have already been range checked.
        // At most 31 days at >=1 minute: these counts and offsets fit without enumeration.
        let first = open + (phase - open.rem_euclid(step)).rem_euclid(step);
        let count = |end: i64| ((end - first).div_euclid(step).max(0)) as usize;
        let cutoff = batch.fetched_at_ms + if include_forming { step } else { 0 };
        Ok(Self {
            parent,
            oldest,
            first,
            step,
            slots: count(close),
            eligible: count(cutoff.min(close)),
        })
    }

    pub(super) fn eligible_slot(&self, open: i64) -> Option<usize> {
        // new() establishes exact phase congruence for all observations.
        (self.first..self.open_at(self.eligible))
            .contains(&open)
            .then(|| ((open - self.first) / self.step) as usize)
    }

    pub(super) fn coverage(
        self,
        missing: impl Iterator<Item = usize>,
    ) -> Result<Coverage, &'static str> {
        Ok(Coverage {
            phase: self.oldest.map_or("nominal", |_| "observed"),
            slots: self.slots,
            eligible_slots: self.eligible,
            missing: missing
                .map(|slot| self.missing(slot))
                .collect::<Result<_, _>>()?,
            uncovered_edges: self.uncovered_edges()?,
        })
    }

    fn open_at(&self, slot: usize) -> i64 {
        self.first + self.step * slot as i64
    }

    fn missing(&self, slot: usize) -> Result<Missing, &'static str> {
        let open = self.open_at(slot);
        let reason = match self.oldest {
            None => "empty_snapshot",
            Some(oldest) if open < oldest => "before_snapshot",
            Some(_) => "absent_from_snapshot",
        };
        Ok(Missing {
            open_utc: render(moment(open)?),
            reason,
        })
    }

    fn uncovered_edges(&self) -> Result<Vec<Span>, &'static str> {
        if self.slots == 0 {
            return Ok(vec![self.parent]);
        }
        let start = self.parent.open.timestamp_millis();
        let end = self.parent.close.timestamp_millis();
        [(start, self.first), (self.open_at(self.slots), end)]
            .into_iter()
            .filter(|(open, close)| open < close)
            .map(|(open, close)| {
                Ok(Span {
                    open: moment(open)?,
                    close: moment(close)?,
                })
            })
            .collect()
    }
}
