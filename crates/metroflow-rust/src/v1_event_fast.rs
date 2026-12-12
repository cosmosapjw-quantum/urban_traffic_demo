//! Physical work counters are session-local and deliberately absent from the wire state.
use super::{QimAdmission, QimEngine, QimTickStats};

#[derive(Clone, Copy, Default)]
pub(super) struct Work {
    pub(super) enabled: bool,
    pub(super) skipped: u64,
    pub(super) direct: u64,
    pub(super) snapshots: u64,
    pub(super) evaluations: u64,
}

impl Work {
    pub(super) fn reuse(self, x: QimTickStats, empty: bool) -> bool {
        self.enabled
            && empty
            && !x.repeat_blocked
            && x.transfers == 0
            && x.sinks == 0
            && x.admissions == 0
    }
}

impl QimEngine<'_> {
    pub(super) fn enable_event_fast(&mut self) -> bool {
        self.event_fast.enabled = self.cfg.clock_events
            && self.cfg.clock_anchors
            && self.cfg.source_causal
            && self.cfg.admit_offer
            && self.cfg.admission == QimAdmission::WholeFootprint
            && self.road_state.clock_anchors
            && self.road_state.clock_events
            && self.cfg.routing.is_none()
            && !self.routing_active()
            && self.road_state.adaptive_free.is_none()
            && !self.ablate_c08
            && self.clock_event_audit == [0; 4];
        self.event_fast.enabled
    }

    pub(super) fn report_work(&self, report: &mut serde_json::Value) {
        let w = self.event_fast;
        if w.enabled {
            let [v, _, r, _] = self.clock_event_audit;
            report["clock_event_audit"]["scope"] =
                "logical event-clock operations retained in checkpoint".into();
            report["event_work"] = serde_json::json!({
                "visits":v, "skipped_settlements":w.skipped, "direct_steps":w.direct,
                "replays":r, "road_evaluations":w.evaluations, "snapshots":w.snapshots
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn event_fast_guard_denies_effects() {
        let w = Work {
            enabled: true,
            ..Work::default()
        };
        let x = QimTickStats::default();
        assert!(w.reuse(x, true));
        assert!(!w.reuse(x, false));
        for y in [
            QimTickStats { transfers: 1, ..x },
            QimTickStats { admissions: 1, ..x },
            QimTickStats { sinks: 1, ..x },
            QimTickStats {
                repeat_blocked: true,
                ..x
            },
        ] {
            assert!(!w.reuse(y, true));
        }
    }
}
