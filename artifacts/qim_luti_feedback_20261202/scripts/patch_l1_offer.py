#!/usr/bin/env python3
"""L1 patch: offer-time admission (spec admit=offer, identity +admit-offer) and the offer/entry audit."""
import sys, pathlib
WT = pathlib.Path(sys.argv[1])
S = WT / "crates/metroflow-rust/src"

def sub(path, old, new, count=1):
    p = S / path
    txt = p.read_text()
    n = txt.count(old)
    if n != count:
        raise SystemExit(f"{path}: expected {count} of {old[:70]!r}, found {n}")
    p.write_text(txt.replace(old, new))

# ---------------- road ----------------
R = "v1_qim_road.rs"
sub(R, """    /// v4 (default): contested receiving storage is shared by the node model's weights;
    /// false = v3 readiness-then-index order.
    pub fair_merge: bool,
}
impl QimConfig {""", """    /// v4 (default): contested receiving storage is shared by the node model's weights;
    /// false = v3 readiness-then-index order.
    pub fair_merge: bool,
    /// qim-offer-v1 (spec admit=offer): a source atom is admitted no earlier than its vehicle
    /// offer instant, carried in `target` while the atom waits at the source; the birth (person
    /// release) stays the ledger's birth moment. false = admission eligibility from the birth.
    pub admit_offer: bool,
}
impl QimConfig {""")
sub(R, "extra_routes: std::sync::Arc::new(Vec::new()), holes_event: true, source_event: true, fair_merge: true }",
    "extra_routes: std::sync::Arc::new(Vec::new()), holes_event: true, source_event: true, fair_merge: true, admit_offer: false }")
sub(R, """    pub fair_merge: bool,
    pub t: f64,""", """    pub fair_merge: bool,
    pub admit_offer: bool,
    pub t: f64,""")
sub(R, """            fair_merge: cfg.fair_merge,
            t,
            cells,""", """            fair_merge: cfg.fair_merge,
            admit_offer: cfg.admit_offer,
            t,
            cells,""")
sub(R, """            a.offset = 0;
            a.target = t;
            a.enter = t;
            let first = self.qim_path_ext(ext, a.tag)[0];
            let k = self.qim_class_ext(ext, a.tag);
            s.ledger[k][0] += a.mass;
            s.totals[0] += a.mass;
            s.totals[2] += a.mass * a.birth;
            if a.birth <= t {
                s.totals[6] += a.mass * t - a.mass * a.birth;
            }""", """            a.offset = 0;
            if s.admit_offer {
                // qim-offer-v1: the offer instant (earliest admission) rides in `target` while
                // the atom is pending; release <= offer <= step end is required.
                let ready = a.target.max(t);
                if !ready.is_finite() || ready > latest + 1e-9 || ready + 1e-9 < a.birth {
                    return Err(val("QIM invalid offer instant (release <= offer <= step end required)"));
                }
                a.target = ready;
            } else {
                a.target = t;
            }
            a.enter = t;
            let first = self.qim_path_ext(ext, a.tag)[0];
            let k = self.qim_class_ext(ext, a.tag);
            s.ledger[k][0] += a.mass;
            s.totals[0] += a.mass;
            s.totals[2] += a.mass * a.birth;
            if s.admit_offer {
                // Pre-offer time (release to offer: the access walk) is inherited, not source wait.
                s.totals[6] += a.mass * a.target - a.mass * a.birth;
            } else if a.birth <= t {
                s.totals[6] += a.mass * t - a.mass * a.birth;
            }""")
sub(R, """        let source_event = whole && s.source_event;
""", """        let source_event = whole && s.source_event;
        let admit_offer = s.admit_offer;
""")
sub(R, "                    let b = (a.birth - t).max(0.);\n",
    "                    let b = ((if admit_offer { a.target } else { a.birth }) - t).max(0.);\n", 2)

# ---------------- engine ----------------
E = "v1_qim_engine.rs"
sub(E, """    pub fair_merge: bool,
    /// Dynamic route choice of car trips (None: fixed routes).""", """    pub fair_merge: bool,
    /// qim-offer-v1 (spec admit=offer): sources admit a vehicle no earlier than its offer.
    pub admit_offer: bool,
    /// Dynamic route choice of car trips (None: fixed routes).""")
sub(E, "holes_event: true, source_event: true, fair_merge: true, routing: None, mm: None, mm_id: None };",
    "holes_event: true, source_event: true, fair_merge: true, admit_offer: false, routing: None, mm: None, mm_id: None };")
sub(E, """                "routing" => {
                    dynamic = match v {""", """                "admit" => {
                    c.admit_offer = match v {
                        "birth" => false,
                        "offer" => true,
                        _ => return Err(bad("QIM spec admit must be birth or offer")),
                    }
                }
                "routing" => {
                    dynamic = match v {""")
sub(E, """        if legacy && c.replica != 1 {""", """        if c.admit_offer && !(c.source_event && c.admission == QimAdmission::WholeFootprint) {
            return Err(bad("QIM spec admit=offer needs event-time sources and whole-footprint admission"));
        }
        if legacy && c.replica != 1 {""")
sub(E, """            if self.fair_merge { "fair" } else { "index" }
        );
        if let Some(r) = &self.routing {""", """            if self.fair_merge { "fair" } else { "index" }
        );
        if self.admit_offer {
            s.push_str(";admit=offer");
        }
        if let Some(r) = &self.routing {""")
sub(E, """            if !self.fair_merge {
                s.push_str("+merge-index");
            }""", """            if !self.fair_merge {
                s.push_str("+merge-index");
            }
            if self.admit_offer {
                s.push_str("+admit-offer");
            }""")
sub(E, """            fair_merge: cfg.fair_merge,
        };
        let mut s = Self {""", """            fair_merge: cfg.fair_merge,
            admit_offer: cfg.admit_offer,
        };
        let mut s = Self {""")
sub(E, """    mm_seed: Option<(Vec<usize>, Vec<u32>)>,
    mm: Option<Box<MmState>>,
}""", """    mm_seed: Option<(Vec<usize>, Vec<u32>)>,
    mm: Option<Box<MmState>>,
    /// Offer/entry audit per vehicle mode (car, freight, bus leg): [first-cell entries,
    /// entries before the offer, largest lead (s), summed lead (s), releases after the offer].
    pub(crate) offer_audit: [[f64; 5]; 3],
}""")
sub(E, """            mm_seed: None,
            mm: None,
        };
        s.integerize(&freight)?;""", """            mm_seed: None,
            mm: None,
            offer_audit: [[0.; 5]; 3],
        };
        s.integerize(&freight)?;""")
sub(E, "offers.push(QimAtom { id, tag: v.tag, offset: 0, mass: 1.0, birth: v.release.min(te), target: t, enter: t });",
    "offers.push(QimAtom { id, tag: v.tag, offset: 0, mass: 1.0, birth: v.release.min(te), target: te, enter: t });")
sub(E, "offers.push(QimAtom { id: vid, tag, offset: 0, mass: 1.0, birth: te, target: t, enter: t });",
    "offers.push(QimAtom { id: vid, tag, offset: 0, mass: 1.0, birth: te, target: te, enter: t });", 3)
sub("v1_qim_mm.rs", "offers.push(QimAtom { id: vid, tag, offset: 0, mass: 1.0, birth: te, target: t, enter: t });",
    "offers.push(QimAtom { id: vid, tag, offset: 0, mass: 1.0, birth: te, target: te, enter: t });")
# first-cell entries for the audit
sub(E, """            let mut sinks: Vec<QimEvent> = Vec::new();
            let mut moves: Vec<QimEvent> = Vec::new();
            let observe = self.route.is_some();
            let stats: QimTickStats = self.road.qim_step(&mut self.road_state, self.dt, offers, &mut |e| {
                if e.to.is_none() {
                    sinks.push(e)
                }
                if observe {
                    moves.push(e)
                }
            })?;""", """            let mut sinks: Vec<QimEvent> = Vec::new();
            let mut moves: Vec<QimEvent> = Vec::new();
            let mut firsts: Vec<(u32, f64)> = Vec::new();
            let observe = self.route.is_some();
            let stats: QimTickStats = self.road.qim_step(&mut self.road_state, self.dt, offers, &mut |e| {
                if e.atom.offset == 0 {
                    firsts.push((e.atom.id, e.atom.enter));
                }
                if e.to.is_none() {
                    sinks.push(e)
                }
                if observe {
                    moves.push(e)
                }
            })?;
            for (id, entered) in firsts {
                let v = &self.vtrips[id as usize];
                let row = &mut self.offer_audit[(v.mode as usize).min(2)];
                row[0] += 1.;
                let lead = v.offered - entered;
                if lead > 1e-9 {
                    row[1] += 1.;
                    row[2] = row[2].max(lead);
                    row[3] += lead;
                }
                if v.release > v.offered + 1e-9 {
                    row[4] += 1.;
                }
            }""")
# state: mode bit 3 and the audit section (admit=offer states only; birth-law states unchanged)
sub(E, "u(&mut b, (self.road_state.holes_event as u64) | ((self.road_state.source_event as u64) << 1) | ((self.road_state.fair_merge as u64) << 2));",
    "u(&mut b, (self.road_state.holes_event as u64) | ((self.road_state.source_event as u64) << 1) | ((self.road_state.fair_merge as u64) << 2) | ((self.road_state.admit_offer as u64) << 3));")
sub(E, """        self.route_encode(&mut b);
        self.mm_encode(&mut b);
        b
    }""", """        self.route_encode(&mut b);
        self.mm_encode(&mut b);
        if self.road_state.admit_offer {
            for row in &self.offer_audit {
                for x in row {
                    f(&mut b, *x);
                }
            }
        }
        b
    }""")
sub(E, """        let want = (self.road_state.holes_event as u64) | ((self.road_state.source_event as u64) << 1) | ((self.road_state.fair_merge as u64) << 2);
        if modes != want {""", """        let want = (self.road_state.holes_event as u64) | ((self.road_state.source_event as u64) << 1) | ((self.road_state.fair_merge as u64) << 2) | ((self.road_state.admit_offer as u64) << 3);
        if modes ^ want == 8 {
            // Checkpoint migration policy between the birth- and offer-admission laws: none. A
            // birth-law state may hold cars that entered before their offers; replay from t = 0.
            return Err(bad("QIM state of the other admission law (admit=birth vs admit=offer): no migration, replay from t = 0"));
        }
        if modes != want {""")
sub(E, """        self.mm_decode(bytes, &mut r.i)?;
        if r.i != bytes.len() { return Err(bad("QIM state trailing bytes")); }""", """        self.mm_decode(bytes, &mut r.i)?;
        if self.road_state.admit_offer {
            for row in self.offer_audit.iter_mut() {
                for x in row.iter_mut() {
                    *x = r.f()?;
                }
            }
        }
        if r.i != bytes.len() { return Err(bad("QIM state trailing bytes")); }""")
sub(E, """        serde_json::json!({
            "model_identity": self.cfg.identity(),
            "run_spec": self.cfg.canonical(),""", """        let audit: Vec<serde_json::Value> = ["car", "freight", "bus_leg"].iter().zip(&self.offer_audit).map(|(m, r)| serde_json::json!({
            "mode": m, "first_cell_entries": r[0], "entries_before_offer": r[1], "max_lead_s": r[2],
            "mean_lead_s": if r[1] > 0. { r[3] / r[1] } else { 0. }, "releases_after_offer": r[4]})).collect();
        serde_json::json!({
            "model_identity": self.cfg.identity(),
            "run_spec": self.cfg.canonical(),
            "offer_entry_audit": {"rows": audit, "admission": if self.road_state.admit_offer { "offer" } else { "birth" },
                "scope": if self.road_state.admit_offer { "whole run (kept in the state)" } else { "since this process started (birth-law state unchanged)" }},""")
print("patched")
