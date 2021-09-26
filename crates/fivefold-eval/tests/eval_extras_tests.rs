use fivefold_core::{Board, Color, Coord, RuleProfile, RuleProfileId};
use fivefold_eval::{
    evaluate_shape_and_foul_pressure, generate_self_play_dataset, run_eval_ablation,
    summarize_dataset_split, train_policy_value_net,
};

#[test]
fn shape_table_detects_renju_foul_pressure_and_bridges() {
    let renju = RuleProfile::from_id(RuleProfileId::RenjuRifDirect);
    let mut b = Board::for_profile(&renju).unwrap();
    // Place Black 3x3 setup so nearby square (7,7) is forbidden.
    for &(r, c) in &[(7, 5), (7, 6), (5, 7), (6, 7)] {
        b.place_stone(Coord::new(r, c), Color::Black).unwrap();
    }
    let m = evaluate_shape_and_foul_pressure(&mut b, &renju, Color::Black);
    assert!(m.black_forbidden_pressure_count >= 1);
    assert!(m.own_bridges >= 1);
}

#[test]
fn dataset_manifest_and_ablation_report_compare_baselines() {
    let (train, holdout, sha) = generate_self_play_dataset(6, 77);
    let manifest = summarize_dataset_split(&train, &holdout, &sha);
    assert!(manifest.zero_leakage_verified);
    assert!(manifest.avg_candidates_per_sample > 1.0);

    let net = train_policy_value_net("ab-test", 101, &train, &holdout, &sha, 4, 2, 3, 0.015);
    let rep = run_eval_ablation(&holdout, &[net]);
    assert_eq!(rep.holdout_samples, holdout.len());
    assert!(!rep.takeaway.is_empty());
}
