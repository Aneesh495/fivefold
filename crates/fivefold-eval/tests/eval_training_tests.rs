use fivefold_core::{Board, Color, Coord, RuleProfile, RuleProfileId};
use fivefold_eval::{
    check_split_leakage, evaluate_classical, generate_self_play_dataset,
    run_three_seed_training_campaign,
};

#[test]
fn classical_eval_prefers_four_over_three_and_detects_urgency() {
    let prof = RuleProfile::from_id(RuleProfileId::Freestyle15);
    let mut b_strong = Board::for_profile(&prof).unwrap();
    for c in 5..=8 {
        b_strong.place_stone(Coord::new(7, c), Color::Black).unwrap();
    }
    let mut b_weak = Board::for_profile(&prof).unwrap();
    for c in 5..=6 {
        b_weak.place_stone(Coord::new(7, c), Color::Black).unwrap();
    }
    let ev_strong = evaluate_classical(&mut b_strong, &prof, Color::Black);
    let ev_weak = evaluate_classical(&mut b_weak, &prof, Color::Black);
    assert!(ev_strong.total_cp > ev_weak.total_cp);
    assert!(ev_strong.immediate_wins >= 1);
}

#[test]
fn three_seed_training_reduces_loss_with_zero_leakage() {
    let (train, holdout, _) = generate_self_play_dataset(6, 42);
    assert!(!train.is_empty());
    assert!(!holdout.is_empty());
    assert!(check_split_leakage(&train, &holdout));

    let (report, net) = run_three_seed_training_campaign(6, 4, 0.015);
    assert!(report.leakage_check_passed);
    assert_eq!(report.seeds.len(), 3);
    assert_eq!(report.per_seed_holdout.len(), 3);
    assert!(net.training_log.first().unwrap().policy_loss > net.training_log.last().unwrap().policy_loss);
    assert!(!net.weights_sha256.is_empty());
}
