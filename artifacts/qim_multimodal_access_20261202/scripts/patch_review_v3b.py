"""qim-mm-v3, part b: one-to-all transit arrivals after at least one ride (also at stops first
reached by the access walk), consistent with the itinerary search."""
import sys

p = sys.argv[1]
s = open(p).read()


def sub(a, b, cnt=1):
    global s
    n = s.count(a)
    assert n == cnt, (n, a[:100])
    s = s.replace(a, b)


sub("""    rbest: Vec<f64>,
    rpar: Vec<u32>,
    rstamp: Vec<u32>,
    egress_w: Vec<f32>,""", """    rbest: Vec<f64>,
    rpar: Vec<u32>,
    rstamp: Vec<u32>,
    /// earliest arrival at a stop after at least one ride (ride, or ride and transfer walk)
    abest: Vec<f64>,
    astamp: Vec<u32>,
    egress_w: Vec<f32>,""")
sub("""            rbest: vec![0.; ns],
            rpar: vec![0; ns],
            rstamp: vec![0; ns],
            egress_w: vec![0.; ns],""", """            rbest: vec![0.; ns],
            rpar: vec![0; ns],
            rstamp: vec![0; ns],
            abest: vec![0.; ns],
            astamp: vec![0; ns],
            egress_w: vec![0.; ns],""")
sub("""            self.rstamp.iter_mut().for_each(|x| *x = 0);""", """            self.rstamp.iter_mut().for_each(|x| *x = 0);
            self.astamp.iter_mut().for_each(|x| *x = 0);""")
sub("""                self.rpar[to] = ci as u32;
                if self.bstamp[to] != st || c.arr < self.best[to] - 1e-9 {""", """                self.rpar[to] = ci as u32;
                if self.astamp[to] != st || c.arr < self.abest[to] {
                    self.astamp[to] = st;
                    self.abest[to] = c.arr;
                }
                if self.bstamp[to] != st || c.arr < self.best[to] - 1e-9 {""")
sub("""                    let a = c.arr + w as f64;
                    if self.bstamp[s2u] != st || a < self.best[s2u] - 1e-9 {""", """                    let a = c.arr + w as f64;
                    if self.astamp[s2u] != st || a < self.abest[s2u] {
                        self.astamp[s2u] = st;
                        self.abest[s2u] = a;
                    }
                    if self.bstamp[s2u] != st || a < self.best[s2u] - 1e-9 {""")
sub("""                    .filter(|&&(s, _)| self.bstamp[s as usize] == st && self.bpar[s as usize].0 != 0)
                    .map(|&(s, w)| self.best[s as usize] + w as f64)""", """                    .filter(|&&(s, _)| self.astamp[s as usize] == st)
                    .map(|&(s, w)| self.abest[s as usize] + w as f64)""")
# test constructors
sub("""            conns, walk_max_crow: 1500., access_max: 900., transfer_max: 300., best: vec![0.; ns], bpar: vec![(0, 0); ns], bstamp: vec![0; ns],
            rbest: vec![0.; ns], rpar: vec![0; ns], rstamp: vec![0; ns], egress_w: vec![0.; ns],""",
    """            conns, walk_max_crow: 1500., access_max: 900., transfer_max: 300., best: vec![0.; ns], bpar: vec![(0, 0); ns], bstamp: vec![0; ns],
            rbest: vec![0.; ns], rpar: vec![0; ns], rstamp: vec![0; ns], abest: vec![0.; ns], astamp: vec![0; ns], egress_w: vec![0.; ns],""")
sub("""            transfer_max: 300., best: vec![0.; ns], bpar: vec![(0, 0); ns], bstamp: vec![0; ns], rbest: vec![0.; ns], rpar: vec![0; ns], rstamp: vec![0; ns],
            egress_w: vec![0.; ns], estamp: vec![0; ns], trip_in: vec![0; nr], tstamp: vec![0; nr], stamp: 0, node_out: vec![Vec::new(); ns], node_in: vec![Vec::new(); ns],""",
    """            transfer_max: 300., best: vec![0.; ns], bpar: vec![(0, 0); ns], bstamp: vec![0; ns], rbest: vec![0.; ns], rpar: vec![0; ns], rstamp: vec![0; ns],
            abest: vec![0.; ns], astamp: vec![0; ns],
            egress_w: vec![0.; ns], estamp: vec![0; ns], trip_in: vec![0; nr], tstamp: vec![0; nr], stamp: 0, node_out: vec![Vec::new(); ns], node_in: vec![Vec::new(); ns],""")
sub("""            access_max: 900., transfer_max: 300., best: vec![0.; ns], bpar: vec![(0, 0); ns], bstamp: vec![0; ns], rbest: vec![0.; ns], rpar: vec![0; ns],
            rstamp: vec![0; ns], egress_w: vec![0.; ns],""", """            access_max: 900., transfer_max: 300., best: vec![0.; ns], bpar: vec![(0, 0); ns], bstamp: vec![0; ns], rbest: vec![0.; ns], rpar: vec![0; ns],
            rstamp: vec![0; ns], abest: vec![0.; ns], astamp: vec![0; ns], egress_w: vec![0.; ns],""")
# the egress test also checks the one-to-all arrival
sub("""        assert_eq!(p.walk_last, 60.);
        assert!((p.arrival - 220.).abs() < 1e-9);
    }""", """        assert_eq!(p.walk_last, 60.);
        assert!((p.arrival - 220.).abs() < 1e-9);
        // one-to-all from door 0 (S at 0 s walk) at 0: ride at 60 -> T at 160, door 1 at 220
        let all = n.transit_all(0, 0., 7200.);
        assert!((all[1] - 220.).abs() < 1e-9, "one-to-all {}", all[1]);
    }""")
open(p, "w").write(s)
print("ok")
