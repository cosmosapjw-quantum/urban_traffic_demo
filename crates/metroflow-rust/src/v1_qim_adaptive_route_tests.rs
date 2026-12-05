// Intervention: the first car's committed branch changes a physical queue; no
// observation is injected. A second car receives that queue report after latency.
#[test]
fn adaptive_route_native_feedback_cut_and_restart() {
    let class = vec![10., 2., 2., 4., 2., 1., 5., 1., 0.2, 0.3, 10., 0., 5.];
    let groups = vec![
        vec![3600., 10., 2., 2., 3600., 1.],
        vec![100., 10., 2., 2., 100., 1.],
        vec![100., 10., 2., 2., 100., 1.],
        vec![100., 10., 2., 2., 100., 1.],
        vec![100., 10., 2., 2., 100., 1.],
    ];
    let paths = vec![vec![1, 2, 4], vec![1, 3, 4], vec![0, 1, 2, 4]];
    let m = serde_json::json!({"static":{"link_ids":["f","c","m","a","d"],
        "route_arcs":[["f","O","I"],["c","I","J"],["m","J","K"],["a","J","K"],["d","K","D"]],
        "route_costs":[["f",360.],["c",10.],["m",10.],["a",10.],["d",10.]],
        "allowed_turns":[["f","c"],["c","m"],["c","a"],["m","d"],["a","d"]],
        "groups":groups,"classes":[class,class],"signals":[null,null,null,null,null],"windows":[]}});
    let run = |dt: f64, first_tag: u32| {
        let road = V1Road::new_shared_routes(
            "adaptive-native-causal".into(),
            dt,
            groups.clone(),
            vec![None; 5],
            paths.clone(),
            vec![(0, 0), (1, 0), (2, 0)],
            vec![class.clone(), class.clone()],
            vec![vec![0], vec![1], vec![2, 3], vec![4]],
            vec![(4, 0., 550., 0.)],
            1000000,
            Some(1000000),
            true,
        )
        .unwrap();
        let build = || {
            let mut q = event_anchor_fixture(&road, dt);
            let cfg=QimRunConfig::parse("kinematic-wave;source=causal;admit=offer;clock=anchors;routing=dynamic;adaptive=finite;enroute=on").unwrap();
            q.cfg = cfg.clone();
            let rc = QimConfig {
                source_causal: true,
                clock_events: true,
                clock_anchors: true,
                admit_offer: true,
                ..QimConfig::new(QimLaw::KinematicWave)
            };
            q.road_state = road.qim_blank_config(0., &rc).unwrap();
            q.vtrips.clear();
            q.tours.clear();
            q.vehicles_offered = [0; 3];
            q.trucks_dispatched = 0;
            q.legs = vec![(
                "fixture".into(),
                2.,
                None,
                0.,
                Arc::new(vec![]),
                0,
                Arc::new(vec![(0., 1.)]),
                Arc::new(vec![(0., 1.)]),
            )];
            q.amounts = vec![[2., 0., 0.]];
            q.children = vec![vec![]];
            q.leg_tag = vec![Some(2)];
            q.leg_completed = vec![0];
            q.leg_completion_times = vec![vec![]];
            q.leg_vehicles = vec![2];
            q.persons_requested[0] = 2;
            for (id, (release, tag)) in [(0., first_tag), (20., 2)].into_iter().enumerate() {
                q.vtrips.push(VTrip {
                    tag,
                    leg: 0,
                    mode: 0,
                    vehicle: id as u32,
                    occupants: 1,
                    release,
                    offered: NAN,
                    exit: NAN,
                    complete: NAN,
                    egress: 0.,
                    cargo: 0.,
                    run: 0,
                });
                q.schedule(release, Ev::Offer, id as u32);
            }
            q.attach_routing(QimRouter::from_manifest(&m).unwrap(), cfg.routing, vec![])
                .unwrap();
            q
        };
        let mut q = build();
        q.enable_route_probes().unwrap();
        q.advance(355., &mut 0.).unwrap();
        let sensor = q.route.as_ref().unwrap().delay.clone();
        let mut resumed = build();
        resumed.decode(&q.encode()).unwrap();
        q.advance(405., &mut 0.).unwrap();
        resumed.advance(405., &mut 0.).unwrap();
        assert_eq!(q.encode(), resumed.encode());
        let mut after = build();
        after.decode(&q.encode()).unwrap();
        let selected = road
            .qim_path_ext(&q.road_state.extra_routes, q.vtrips[1].tag)
            .to_vec();
        let queued = q
            .road_state
            .cells
            .iter()
            .position(|c| c.queue.iter().any(|v| v.id == 1))
            .unwrap();
        q.advance(650., &mut 0.).unwrap();
        after.advance(650., &mut 0.).unwrap();
        assert_eq!(q.encode(), after.encode());
        q.check().unwrap();
        assert_eq!(q.vehicles_completed[0], 2);
        let probes = q.route_probes_report().unwrap();
        println!(
            "ADAPTIVE_ROUTE_WITNESS {}",
            serde_json::json!({"dt_s":dt,"first_tag":first_tag,"delay_at_source_300_s":sensor,
            "second_route":selected,"second_cell_405_s":queued,"completed":q.vehicles_completed[0],"trip_exit_s":q.vtrips[1].exit,
            "probes":probes["records"]})
        );
        (sensor, selected, queued, q.vtrips[1].exit)
    };
    for dt in [5., 2.5, 1.25] {
        let main = run(dt, 0);
        let alt = run(dt, 1);
        assert!(main.0[2] > 120. && alt.0[3] > 120.);
        assert_eq!(main.1, [0, 1, 3, 4]);
        assert_eq!(alt.1, [0, 1, 2, 4]);
        assert_eq!(main.2, 3);
        assert_eq!(alt.2, 2);
    }
}
