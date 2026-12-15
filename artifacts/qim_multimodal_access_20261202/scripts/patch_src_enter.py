import sys
p = sys.argv[1]
s = open(p).read()


def sub(a, b):
    global s
    assert s.count(a) == 1, a[:70]
    s = s.replace(a, b)


sub("""    pub mov_diag: BTreeMap<(u32, u32), [f64; 3]>,
""", """    pub mov_diag: BTreeMap<(u32, u32), [f64; 3]>,
    /// Diagnostics only (never in the state): time each road trip entered its first cell (source
    /// admission), recorded from its first move when a trip table is requested.
    pub src_enter: Option<BTreeMap<u32, f64>>,
""")
sub("""            mov_diag: BTreeMap::new(),
        });""", """            mov_diag: BTreeMap::new(),
            src_enter: std::env::var("METROFLOW_QIM_TRIP_TABLE").ok().map(|_| BTreeMap::new()),
        });""")
sub("""                if !r.mov_watch.is_empty() && r.mov_watch.contains(&(i as u32)) {""", """                if let Some(se) = r.src_enter.as_mut() {
                    se.entry(e.atom.id).or_insert(e.atom.enter);
                }
                if !r.mov_watch.is_empty() && r.mov_watch.contains(&(i as u32)) {""")
sub("""orig_free_s,final_free_s\\n");""", """orig_free_s,final_free_s,entered\\n");""")
sub("""                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.3},{:.3}\\n",""",
    """                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.3},{:.3},{}\\n",""")
sub("""                fc(po),
                fc(pf)
            ));""", """                fc(po),
                fc(pf),
                self.route.as_ref().and_then(|r| r.src_enter.as_ref()).and_then(|m| m.get(&(id as u32)).copied()).unwrap_or(f64::NAN)
            ));""")
open(p, "w").write(s)
print("ok")
