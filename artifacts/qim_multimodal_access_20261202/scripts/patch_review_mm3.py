"""Review repairs (qim-mm-v2), part 3: end-of-day test assertions; lineage start-city check."""
import sys

e, pr = sys.argv[1], sys.argv[2]


def subf(path, a, b, cnt=1):
    s = open(path).read()
    n = s.count(a)
    assert n == cnt, (path, n, a[:90])
    open(path, "w").write(s.replace(a, b))


subf(e, """        assert!(returns > 0, "returns must exist by noon");
        assert!(q.vehicles_completed[2] > 0 && mm.counters[1] > 0);
        let _ = std::fs::remove_file(&path);""", """        assert!(returns > 0, "returns must exist by noon");
        assert!(q.vehicles_completed[2] > 0 && mm.counters[1] > 0);
        // (v) to the end of the day: nobody is left waiting at a stop after the last run of its
        // line (denied persons replan or are stranded), queues stay in order of arrival (check),
        // and the top-level person ledger carries the multimodal layer's totals.
        q.advance(86400., &mut wall).unwrap();
        q.check().unwrap();
        let rep = q.mm_report();
        let tr = &rep["by_mode"]["transit"];
        println!(
            "QIM_MM_CONTRACT at 86400: completed {}, waiting {}, stranded {}, replanned {}, denied {}",
            tr["completed"], tr["waiting"], tr["stranded"], tr["persons_replanned"], tr["persons_denied_at_least_once"]
        );
        assert_eq!(tr["waiting"].as_u64(), Some(0), "persons wait at a stop that no run will reach");
        let full = q.report();
        let m = q.mm_ledger_totals().unwrap();
        assert_eq!(full["persons"]["completed"][3].as_u64(), Some(m[2]));
        assert_eq!(full["product"]["person_legs"]["multimodal_requested"].as_u64(), Some(q.persons_requested[3]));
        assert_eq!(full["product"]["bus"]["vehicle_runs_offered"].as_u64(), Some(m[5]));
        let _ = std::fs::remove_file(&path);""")

subf(pr, """        if growth["status"].as_str() != Some("APPLIED") || growth["next_city_identity"] != st["city_identity"] {
            return Err(bad("lineage: the growth step did not produce this manifest's city"));
        }""", """        if growth["status"].as_str() != Some("APPLIED") || growth["next_city_identity"] != st["city_identity"] {
            return Err(bad("lineage: the growth step did not produce this manifest's city"));
        }
        // ... and it started from the frozen city (D08's native snapshot identity of the case)
        let (_, start) = native_snapshot(root, case, matrix)?;
        if growth["city_identity"].as_str() != Some(start.identity.as_str()) {
            return Err(bad("lineage: the growth step did not start from the frozen city"));
        }""")
print("ok")
