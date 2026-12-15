// Independent combinatorial reconciliation of the reused brute oracle.
fn main() {
    let mut g = [0u64; 4];
    for mass in 0..4 {
        for eligible in 0..2 {
            for allocation in 0..4 {
                if allocation <= mass * eligible {
                    g[allocation] += 1;
                }
            }
        }
    }
    assert_eq!(g, [8, 3, 2, 1]);
    let mut by_total = [0u64; 10];
    for x in 0..4 {
        for y in 0..4 {
            for z in 0..4 {
                by_total[x+y+z] += g[x]*g[y]*g[z];
            }
        }
    }
    let actual_candidates: u64 = by_total.iter().sum();
    let cumulative = std::array::from_fn::<u64, 4, _>(|c| by_total[..=c].iter().sum());
    let multiplicity = std::array::from_fn::<u64, 4, _>(|c| (4-c as u64).pow(4)-(3-c as u64).pow(4));
    let actual_pairs: u64 = cumulative.iter().sum();
    let represented: u64 = cumulative.iter().zip(multiplicity).map(|(a,b)| a*b).sum();
    assert_eq!(actual_candidates, 2744);
    assert_eq!(cumulative, [512, 1088, 1688, 2195]);
    assert_eq!(multiplicity, [175, 65, 15, 1]);
    assert_eq!(actual_pairs, 5483);
    assert_eq!(represented, 187835);
    println!("{{\"g\":{g:?},\"cumulative\":{cumulative:?},\"capacity_minimum_multiplicity\":{multiplicity:?},\"actual_candidates\":{actual_candidates},\"actual_feasible_capacity_pairs\":{actual_pairs},\"represented_original_feasible_allocations\":{represented},\"verified\":true}}");
}
