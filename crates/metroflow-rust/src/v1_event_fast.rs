//! Physical work counters are session-local and deliberately absent from the wire state.
use super::{QimAdmission, QimEngine, QimTickStats};

#[derive(Clone, Copy, Default)]
pub(super) struct Work {
    pub(super) enabled: bool,
    pub(super) start_visits: u64,
    pub(super) start_replays: u64,
    pub(super) skipped: u64,
    pub(super) direct: u64,
    pub(super) snapshots: u64,
    pub(super) evaluations: u64,
    pub(super) strict_candidates: u64,
    pub(super) strict_holds: u64,
    pub(super) strict_extra_elisions: u64,
    pub(super) missed_sink_events: u64,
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
        let ok = self.cfg.clock_events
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
            && self.series.is_empty()
            && self.preview_workspace.snapshots() == 0
            && self.event_fast.evaluations == 0
            && self.clock_event_audit[0] == self.clock_event_audit[1]
            && self.clock_event_audit[3] == 2 * self.clock_event_audit[0]
            && self.clock_event_audit[2] <= self.clock_event_audit[0];
        if !ok {
            return false;
        }
        self.event_fast.enabled = true;
        self.event_fast.start_visits = self.clock_event_audit[0];
        self.event_fast.start_replays = self.clock_event_audit[2];
        true
    }

    pub(super) fn report_work(&self, report: &mut serde_json::Value) {
        let w = self.event_fast;
        if w.enabled {
            let [v_cum, _, r_cum, _] = self.clock_event_audit;
            let v = v_cum.checked_sub(w.start_visits).expect("monotone visits");
            let r = r_cum.checked_sub(w.start_replays).expect("monotone replays");
            report["clock_event_audit"]["scope"] =
                "logical event-clock operations retained in checkpoint".into();
            report["event_work"] = serde_json::json!({
                "visits":v, "skipped_settlements":w.skipped, "direct_steps":w.direct,
                "replays":r, "road_evaluations":w.evaluations, "snapshots":w.snapshots,
                "strict_candidates":w.strict_candidates, "strict_holds":w.strict_holds,
                "strict_extra_elisions":w.strict_extra_elisions,
                "missed_sink_events":w.missed_sink_events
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
