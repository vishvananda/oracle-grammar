use crate::engine::rank_readings_by;
use crate::model::value::node;

#[test]
fn supplied_context_orders_all_readings_and_preserves_ties() {
    let readings = [node!([1]), node!([2]), node!([3]), node!([4])];
    let preferred = [&readings[1], &readings[3]];
    let ranked = rank_readings_by(&readings, |reading| preferred.contains(&reading));
    assert_eq!(
        ranked,
        [&readings[1], &readings[3], &readings[0], &readings[2]]
    );
    assert_eq!(readings, [node!([1]), node!([2]), node!([3]), node!([4])]);
}
