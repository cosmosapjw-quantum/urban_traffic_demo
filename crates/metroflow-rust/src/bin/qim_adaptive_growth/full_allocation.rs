//! Independent finite fixtures for the actual native Rule B allocator.
//!
//! The expected integer ledgers below are specified before calling production
//! qim_luti::plan_for. No local water-filling implementation supplies the oracle.
//! Laboratory growth costs and spatial adapter records are separate synthetic
//! inputs; these fixtures make no empirical or full-city prediction claim.
use super::full_response;
use super::*;
use _metroflow_rust::qim_luti::{self, Config, Judgement, Plan, State, Stock};
use std::collections::BTreeSet;

fn state(stocks: &[(&str, u64, u64)], increment: u64) -> State {
    State {
        schema: "qim_luti_state_v1".into(),
        luti: qim_luti::LUTI_ID.into(),
        config: Config {
            case: "synthetic-allocation-fixture".into(),
            adapter: "full".into(),
            rule: "B".into(),
            fixed_placements: BTreeMap::new(),
            increment,
            service: "none".into(),
            bridge_urban: false,
            tie_z: 1.,
            road_patch: None,
        },
        epoch: 0,
        time_s: 0.,
        city_identity: "fixture-city-0".into(),
        run_city_identity: "fixture-run-0".into(),
        manifest_static_identity: "fixture-static-0".into(),
        stocks: stocks
            .iter()
            .map(|&(id, original, base_capacity)| Stock {
                id: id.into(),
                original,
                inmigrants: 0,
                base_capacity,
                added: 0,
            })
            .collect(),
        pending: 0,
        requested_inmigrants: 0,
        chain: vec![],
        last_projects: vec![],
        doors: stocks
            .iter()
            .map(|&(id, _, _)| (id.into(), format!("door-{id}")))
            .collect(),
        services: vec!["none".into()],
        mm_identity: "fixture-mm-0".into(),
        run_spec: "fixture-allocation-law".into(),
    }
}

fn access(state: &State, impedance: &[Option<f64>]) -> R<Value> {
    require(
        impedance.len() == state.stocks.len(),
        "fixture score census",
    )?;
    let rows = state
        .stocks
        .iter()
        .zip(impedance)
        .map(|(stock, imp)| {
            // The unequal-score fixture uses two explicitly eligible medians:
            // 1800 s at impedance1/4, 0 s at impedance3/4. The other fixtures
            // use 600 s. The score, not a survivor-cost rank, drives Rule B.
            let median = match imp {
                Some(x) if *x == 0.25 => 1800.,
                Some(x) if *x == 0.75 => 0.,
                _ => 600.,
            };
            json!({"block":stock.id, "no_observation":imp.is_none(),
            "requested":if imp.is_some(){10.}else{0.},
            "median_full_s":imp.map(|_|median),
            "impedance_mean":imp.unwrap_or(0.), "impedance_se":0.})
        })
        .collect::<Vec<_>>();
    Ok(
        json!({"binding":{"manifest_static_identity":state.manifest_static_identity,
        "city_identity":state.run_city_identity,"end_s":86400.,
        "run_spec":format!("{};mm={}",state.run_spec,state.mm_identity)},
        "full":{"schema":"qim_access_full_v1","end_s":86400.,
            "total_opportunities":4.,"rows":rows}}),
    )
}

fn work_record(cost: Option<f64>) -> Value {
    let (requested, completed, sum) = cost
        .map(|c| (10_u64, 10_u64, 10. * c))
        .unwrap_or((0, 0, 0.));
    json!({"full":{"choice_by_purpose_od":[["lab-home","lab-work","\"work\"",requested,completed,sum]]}})
}
fn growth(prior: u64, cost: Option<f64>, p: &full_response::Params) -> R<(u64, Value)> {
    let input = work_record(cost);
    let observed = full_response::purpose_cost(&input, "work")?;
    require(observed == cost, "synthetic work-purpose observation")?;
    let requested = full_response::update_growth(prior, observed, p)?;
    Ok((
        requested,
        json!({"prior_requested":prior,"work_record":input,
        "observed_work_cost_s":observed,"next_requested":requested,
        "source":"synthetic laboratory purpose ledger; separate from spatial adapter fixture"}),
    ))
}
fn plan_value(plan: &Plan) -> Value {
    json!({"placed_by_stock":plan.placed,"projects_index_units":plan.projects,
        "pending":plan.pending,"band":plan.band})
}
fn input_ledger(state: &State) -> R<()> {
    state.config.check().map_err(|e| e.to_string())?;
    require(
        state.schema == "qim_luti_state_v1"
            && state.luti == qim_luti::LUTI_ID
            && state.config.rule == "B"
            && state.config.adapter == "full",
        "fixture native state/config",
    )?;
    let mut last = "";
    let mut housed = 0_u64;
    for stock in &state.stocks {
        require(stock.id.as_str() > last, "fixture sorted unique blocks")?;
        last = &stock.id;
        let residents = stock
            .original
            .checked_add(stock.inmigrants)
            .ok_or("fixture resident overflow")?;
        let capacity = stock
            .base_capacity
            .checked_add(stock.added)
            .ok_or("fixture capacity overflow")?;
        require(residents <= capacity, "fixture stock capacity")?;
        housed = housed
            .checked_add(stock.inmigrants)
            .ok_or("fixture housed overflow")?;
    }
    require(
        housed.checked_add(state.pending) == Some(state.requested_inmigrants),
        "fixture cumulative requested=placed+pending",
    )
}
fn ledger(state: &State, plan: &Plan, judgements: &[Judgement]) -> R<Value> {
    input_ledger(state)?;
    let n = state
        .config
        .increment
        .checked_add(state.pending)
        .ok_or("fixture applicants overflow")?;
    require(
        plan.placed.len() == state.stocks.len() && judgements.len() == state.stocks.len(),
        "native allocation stock census",
    )?;
    let mut added = vec![0_u64; state.stocks.len()];
    let mut indices = BTreeSet::new();
    require(
        plan.projects.len() <= 10 && plan.band.is_none(),
        "Rule B seasonal project limit",
    )?;
    for &(index, units) in &plan.projects {
        require(
            index < state.stocks.len() && indices.insert(index),
            "unique project stock",
        )?;
        let stock = &state.stocks[index];
        require(
            units == (stock.capacity() / 20).max(1),
            "declared project unit rule",
        )?;
        added[index] = units;
    }
    let mut total = 0_u64;
    let mut rows = Vec::new();
    for (i, stock) in state.stocks.iter().enumerate() {
        let j = &judgements[i];
        require(j.block == stock.id, "native judgement ordering")?;
        let before = stock.residents();
        let after = before
            .checked_add(plan.placed[i])
            .ok_or("placement overflow")?;
        let capacity = stock
            .capacity()
            .checked_add(added[i])
            .ok_or("project capacity overflow")?;
        require(after <= capacity, "native housing capacity exceeded")?;
        require(
            plan.placed[i] == 0
                || (j.eligible && before > 0 && state.doors.contains_key(&stock.id)),
            "allocation outside eligible residential door",
        )?;
        require(
            added[i] == 0 || plan.placed[i] > stock.capacity() - before,
            "project must be required by allocation beyond vacancy",
        )?;
        total = total
            .checked_add(plan.placed[i])
            .ok_or("placement sum overflow")?;
        rows.push(
            json!({"block":stock.id,"before_residents":before,"before_capacity":stock.capacity(),
            "placed":plan.placed[i],"project_units":added[i],"after_residents":after,
            "after_capacity":capacity,"eligible":j.eligible,"no_observation":j.no_observation,
            "score":j.score}),
        );
    }
    require(
        total.checked_add(plan.pending) == Some(n),
        "native offered=placed+pending",
    )?;
    Ok(
        json!({"passed":true,"increment":state.config.increment,"previous_pending":state.pending,
        "offered":n,"placed":total,"pending":plan.pending,
        "projects":plan.projects.len(),"stocks":rows}),
    )
}

fn case(
    name: &str,
    description: &str,
    state: &State,
    record: &Value,
    expected: Plan,
    scores: &[f64],
    eligibility: &[bool],
    growth_record: Value,
) -> R<(Value, Plan)> {
    input_ledger(state)?;
    require(
        scores.len() == state.stocks.len() && eligibility.len() == state.stocks.len(),
        "independently specified expected judgement census",
    )?;
    let state_before = serde_json::to_vec(state)?;
    let access_before = serde_json::to_vec(record)?;
    let (actual, judgements) = qim_luti::plan_for(state, record, "B").map_err(|e| e.to_string())?;
    // Compare the external expected plan before deriving any general invariant.
    require(actual==expected,&format!("independent native allocation fixture failed: {name}: expected {expected:?}, actual {actual:?}"))?;
    for (i, j) in judgements.iter().enumerate() {
        require(
            j.score.to_bits() == scores[i].to_bits() && j.eligible == eligibility[i],
            &format!("independent native judgement fixture {name}"),
        )?;
    }
    let closure = ledger(state, &actual, &judgements)?;
    require(
        state_before == serde_json::to_vec(state)? && access_before == serde_json::to_vec(record)?,
        "allocation planner mutated input",
    )?;
    Ok((
        json!({"name":name,"passed":true,"external_expected_derivation":description,
        "input_state":state,"spatial_access_input":record,"calibrated_growth_input":growth_record,
        "expected":plan_value(&expected),"actual":plan_value(&actual),
        "expected_scores":scores,"expected_eligibility":eligibility,"ledger":closure,
        "production_consumer":"qim_luti::plan_for -> judge -> rule_b -> water_fill",
        "input_state_sha256":sha(&state_before),"access_sha256":sha(&access_before),
        "input_preserved":true}),
        actual,
    ))
}

fn expected(placed: &[u64], projects: &[(usize, u64)], pending: u64) -> Plan {
    Plan {
        placed: placed.to_vec(),
        projects: projects.to_vec(),
        pending,
        band: None,
    }
}

/// Native finite fixture receipt. No file I/O, city generation, or engine execution.
pub(super) fn validate() -> R<Value> {
    let p = full_response::fit_params(0.15, 43200., 43200., 0.5)?;
    let calibration = full_response::calibration_report(&p)?;
    require(
        calibration["pass"] == true,
        "native synthetic calibration fixture",
    )?;
    let (baseline, base_rec) = growth(1000, Some(43200.), &p)?;
    let (low, low_rec) = growth(1000, Some(36000.), &p)?;
    let (high, high_rec) = growth(1000, Some(50400.), &p)?;
    require(
        [baseline, low, high] == [1000, 1250, 750],
        "external calibrated inflow targets",
    )?;
    let mut cases = Vec::new();

    let equal = state(&[("a", 1076, 2000), ("b", 1076, 2000)], baseline);
    let equal_access = access(&equal, &[Some(0.5), Some(0.5)])?;
    cases.push(case("equal_access",
        "Each block has924 existing vacancies and100 possible project units, hence equal developable capacity1024. Equal scores2 share1000 as500+500. Neither share uses a project.",
        &equal,&equal_access,expected(&[500,500],&[],0),&[2.,2.],&[true,true],base_rec.clone())?.0);

    let unequal = state(&[("a", 1076, 2000), ("b", 1076, 2000)], high);
    let unequal_access = access(&unequal, &[Some(0.25), Some(0.75)])?;
    cases.push(case("unequal_score",
        "Developable capacities are both1024; scores1:3 give ideal shares187.5:562.5 from750. Both remain below924 vacancies. The equal largest remainders award the one residual person to lower stock index:188,562. All intermediate factors are dyadic here.",
        &unequal,&unequal_access,expected(&[188,562],&[],0),&[1.,3.],&[true,true],high_rec.clone())?.0);

    let tight = state(&[("a", 1950, 2000), ("b", 1950, 2000)], high);
    let tight_access = access(&tight, &[Some(0.5), Some(0.5)])?;
    let (tight_receipt,tight_plan)=case("insufficient_vacancy",
        "There are50 vacancies plus100 project units per block. Requested750 exceeds total developable capacity300, so each block receives150, both100-unit projects are necessary, and450 remain pending.",
        &tight,&tight_access,expected(&[150,150],&[(0,100),(1,100)],450),
        &[2.,2.],&[true,true],high_rec.clone())?;
    cases.push(tight_receipt);

    // External next-state ledger after the preceding exact expected plan.
    // This is deliberately explicit rather than invoking a local allocation model.
    let mut carried = tight.clone();
    carried.epoch = 1;
    carried.time_s = 604800.;
    carried.city_identity = "fixture-city-1".into();
    carried.run_city_identity = "fixture-run-1".into();
    carried.manifest_static_identity = "fixture-static-1".into();
    carried.mm_identity = "fixture-mm-1".into();
    for stock in &mut carried.stocks {
        stock.inmigrants = 150;
        stock.added = 100;
    }
    carried.pending = tight_plan.pending;
    carried.requested_inmigrants = 750;
    carried.last_projects = vec!["a".into(), "b".into()];
    let (carry_increment, carry_rec) = growth(high, None, &p)?;
    require(
        carry_increment == 750,
        "missing work observation retains previous request",
    )?;
    carried.config.increment = carry_increment;
    let carry_access = access(&carried, &[Some(0.5), Some(0.5)])?;
    let (mut carry_receipt,carry_plan)=case("pending_carry",
        "The preceding request750 housed300 and left450 outside. With missing work observation the next request remains750; native plan_for must offer1200=450+750. Both now-full2100-capacity blocks can add exactly105 each, giving placements105+105 and pending990. Cumulative housed510 plus pending990 equals cumulative requests1500.",
        &carried,&carry_access,expected(&[105,105],&[(0,105),(1,105)],990),
        &[2.,2.],&[true,true],carry_rec)?;
    let cumulative_housed = carried.stocks.iter().map(|s| s.inmigrants).sum::<u64>()
        + carry_plan.placed.iter().sum::<u64>();
    require(
        cumulative_housed == 510 && cumulative_housed + carry_plan.pending == 1500,
        "independent two-epoch pending census",
    )?;
    carry_receipt["cumulative_expected"] = json!({"requested":1500,"housed":510,"pending":990});
    cases.push(carry_receipt);

    let names = (0..12).map(|i| format!("b{i:02}")).collect::<Vec<_>>();
    let stocks = names
        .iter()
        .map(|s| (s.as_str(), 1000, 1000))
        .collect::<Vec<_>>();
    let exhausted = state(&stocks, low);
    let exhausted_access = access(&exhausted, &vec![Some(0.5); 12])?;
    cases.push(case("exhausted_site",
        "Twelve full1000-capacity blocks each have only one50-unit project this season. The ten-project budget admits exactly the first ten tied sites:500 housed,750 pending from1250. This is seasonal project-budget exhaustion, not an invented permanent depletion rule.",
        &exhausted,&exhausted_access,
        expected(&[50,50,50,50,50,50,50,50,50,50,0,0],
            &[(0,50),(1,50),(2,50),(3,50),(4,50),(5,50),(6,50),(7,50),(8,50),(9,50)],750),
        &[2.;12],&[true;12],low_rec.clone())?.0);

    let missing = state(&[("a", 1076, 2000), ("b", 1076, 2000)], baseline);
    let missing_access = access(&missing, &[None, None])?;
    cases.push(case("no_observed_eligible_site",
        "Positive vacancy alone does not authorize placement. Both full-denominator rows explicitly have no observation, so there are no eligible sites; all1000 remain pending and no project is built.",
        &missing,&missing_access,expected(&[0,0],&[],1000),&[0.,0.],&[false,false],base_rec.clone())?.0);

    let mut doorless = state(&[("a", 1076, 2000), ("b", 1076, 2000)], low);
    doorless.doors.clear();
    let doorless_access = access(&doorless, &[Some(0.5), Some(0.5)])?;
    cases.push(case("no_residential_door",
        "The adapter declares both blocks eligible, but neither has a registered residential door. The actual allocation candidate filter must leave all1250 pending despite available housing.",
        &doorless,&doorless_access,expected(&[0,0],&[],1250),&[2.,2.],&[true,true],low_rec)?.0);

    // Causal input guards exercise production judge/plan_for, not a receipt hash.
    let mut controls = Vec::new();
    for field in [
        "manifest_static_identity",
        "city_identity",
        "run_spec",
        "end_s",
    ] {
        let mut altered = equal_access.clone();
        altered["binding"][field] = if field == "end_s" {
            json!(43200.)
        } else {
            json!("other-epoch")
        };
        let rejected = qim_luti::plan_for(&equal, &altered, "B").is_err();
        require(
            rejected,
            "native allocation must reject foreign/incomplete observation",
        )?;
        controls.push(
            json!({"mutation":field,"rejected_by_actual_native_consumer":true,
            "hash_guard_used":false}),
        );
    }
    let mandatory = [
        "equal_access",
        "insufficient_vacancy",
        "exhausted_site",
        "pending_carry",
        "unequal_score",
    ];
    require(
        mandatory.iter().all(|name| {
            cases
                .iter()
                .any(|x| x["name"] == *name && x["passed"] == true)
        }),
        "full frozen allocation-validation fixture census",
    )?;
    Ok(
        json!({"schema":"metroflow-full-q04-native-allocation-fixtures-v1",
        "status":"PASS_NATIVE_SYNTHETIC_ALLOCATION","passed":true,
        "required_fixtures":mandatory,"fixture_count":cases.len(),"fixtures":cases,
        "native_binding_controls":controls,"calibration":calibration,
        "compiled_allocator_source_sha256":sha(include_bytes!("../../qim_luti.rs")),
        "compiled_response_source_sha256":sha(include_bytes!("full_response.rs")),
        "compiled_fixture_source_sha256":sha(include_bytes!("full_allocation.rs")),
        "method":"explicit expected integer ledgers checked against actual production plan_for; no duplicate allocator oracle",
        "empirical_fit_or_prediction":false,"physical_days_launched":0,
        "scope":"finite native Rule B decisions, calibrated-request consumption, capacity/site limits and pending carry; full snapshot/materialization and city trajectories remain campaign obligations"}),
    )
}

/// Recompute actual native fixtures and require canonical typed receipt identity.
pub(super) fn validate_receipt(receipt: &Value) -> R<()> {
    let current = validate()?;
    require(
        serde_json::to_vec(receipt)? == serde_json::to_vec(&current)?,
        "native allocation receipt differs from fresh fixture recomputation",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_frozen_allocation_cases_use_actual_native_plan_for() {
        let report = validate().unwrap();
        assert_eq!(report["passed"], true);
        assert_eq!(report["fixture_count"], 7);
        assert_eq!(report["required_fixtures"].as_array().unwrap().len(), 5);
        validate_receipt(&report).unwrap();
    }
    #[test]
    fn receipt_consumer_rejects_changed_expected_actual_and_inputs() {
        let report = validate().unwrap();
        let mut changed = report.clone();
        changed["fixtures"][0]["actual"]["placed_by_stock"][0] = json!(501);
        assert!(validate_receipt(&changed).is_err());
        changed = report.clone();
        changed["fixtures"][2]["expected"]["projects_index_units"][0][1] = json!(99);
        assert!(validate_receipt(&changed).is_err());
        changed = report.clone();
        changed["fixtures"][3]["actual"]["pending"] = json!(989);
        assert!(validate_receipt(&changed).is_err());
        changed = report.clone();
        changed["fixtures"][1]["spatial_access_input"]["full"]["rows"][0]["impedance_mean"] =
            json!(0.5);
        assert!(validate_receipt(&changed).is_err());
        changed = report.clone();
        changed["calibration"]["pass"] = json!(false);
        assert!(validate_receipt(&changed).is_err());
    }
    #[test]
    fn low_baseline_high_calibration_requests_enter_real_allocator() {
        let p = full_response::fit_params(0.15, 43200., 43200., 0.5).unwrap();
        for (cost, count, left, right) in [
            (36000., 1250, 625, 625),
            (43200., 1000, 500, 500),
            (50400., 750, 375, 375),
        ] {
            let (n, record) = growth(1000, Some(cost), &p).unwrap();
            assert_eq!(n, count);
            let state = state(&[("a", 1076, 2000), ("b", 1076, 2000)], n);
            let input = access(&state, &[Some(0.5), Some(0.5)]).unwrap();
            case(
                "calibrated_request_sensitivity",
                "Equal scores and capacities split the explicit calibrated request equally.",
                &state,
                &input,
                expected(&[left, right], &[], 0),
                &[2., 2.],
                &[true, true],
                record,
            )
            .unwrap();
        }
    }
}
