import sys
p = sys.argv[1]
s = open(p).read()


def sub(a, b, cnt=1):
    global s
    assert s.count(a) == cnt, (s.count(a), a[:80])
    s = s.replace(a, b)


sub("""    /// Arterial corridor lines, 5 min peak / 10 min base headway, 60 persons.
    ArterialHigh,
}""", """    /// Arterial corridor lines, 5 min peak / 10 min base headway, 60 persons.
    ArterialHigh,
    /// Arterial-base lines with the base headways halved on one chain only (`arterial-targeted:N`,
    /// chain N of the arterial design); the planner picks N from an earlier day's observed loads.
    ArterialTargeted(u8),
}""")
sub("""            "arterial-high" => Service::ArterialHigh,
            _ => return Err(bad("service must be none, original24, k12paired48, arterial-base or arterial-high")),""",
    """            "arterial-high" => Service::ArterialHigh,
            t if t.starts_with("arterial-targeted:") => {
                let c: u8 = t["arterial-targeted:".len()..].parse().map_err(|_| bad("arterial-targeted:N with a chain number N >= 1"))?;
                if c == 0 {
                    return Err(bad("arterial-targeted:N with a chain number N >= 1"));
                }
                Service::ArterialTargeted(c)
            }
            _ => return Err(bad("service must be none, original24, k12paired48, arterial-base, arterial-high or arterial-targeted:N")),""")
sub("""    fn id(&self) -> &'static str {
        match self {""", """    fn id(&self) -> String {
        if let Service::ArterialTargeted(c) = self {
            return format!("arterial-targeted:{c}");
        }
        match self {""")
# the match arms return &'static str; convert at the end of the match
i = s.index("    fn id(&self) -> String {")
j = s.index("Service::ArterialHigh => \"arterial-high\",", i)
k = s.index("}", j)  # closing brace of match
s = s[:k] + "Service::ArterialTargeted(_) => unreachable!(),\n        }\n        .to_string()" + s[k + 1:]
sub("""    periods: &[(f64, f64, f64)],
    capacity: f64,
) -> CoreResult<(Vec<Line>, Value)> {""", """    periods: &[(f64, f64, f64)],
    capacity: f64,
    upgrade: Option<(usize, &[(f64, f64, f64)])>,
) -> CoreResult<(Vec<Line>, Value)> {""")
sub("""            lines.push(Line { id: format!("art-{:02}-{}", c + 1, if fwd { "f" } else { "b" }), stops, legs, capacity, dwell: 10., departures: deps.clone() });""",
    """            let dep = match upgrade {
                Some((u, hp)) if u == c + 1 => departures(hp),
                _ => deps.clone(),
            };
            lines.push(Line { id: format!("art-{:02}-{}", c + 1, if fwd { "f" } else { "b" }), stops, legs, capacity, dwell: 10., departures: dep });""")
sub(""""chains": stats, "periods": periods})))""", """"chains": stats, "periods": periods, "upgraded_chain": upgrade.map(|(u, hp)| json!({"chain": u, "periods": hp}))})))""")
sub("""        Service::ArterialBase => arterial_lines(&sections, &node_ix, &xy, &net, &ids, &base_periods, 60.)?,
        Service::ArterialHigh => arterial_lines(&sections, &node_ix, &xy, &net, &ids, &high_periods, 60.)?,""",
    """        Service::ArterialBase => arterial_lines(&sections, &node_ix, &xy, &net, &ids, &base_periods, 60., None)?,
        Service::ArterialHigh => arterial_lines(&sections, &node_ix, &xy, &net, &ids, &high_periods, 60., None)?,
        Service::ArterialTargeted(c) => {
            let (l, d) = arterial_lines(&sections, &node_ix, &xy, &net, &ids, &base_periods, 60., Some((c as usize, &high_periods[..])))?;
            if !l.iter().any(|x| x.id.starts_with(&format!("art-{:02}-", c))) {
                return Err(bad("arterial-targeted: no such chain"));
            }
            (l, d)
        }""")
open(p, "w").write(s)
print("ok")
