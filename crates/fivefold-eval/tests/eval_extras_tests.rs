use fivefold_core::{Board, Color, Coord, RuleProfile, RuleProfileId};
use fivefold_eval::{
    compare_model_weights, compute_move_priors, diagnose_training_samples,
    evaluate_opening_balance_table, evaluate_shape_and_foul_pressure, evaluate_tactical_v2,
    evaluate_value_calibration, fine_tune_value_td_lambda, generate_mixed_profile_curriculum,
    generate_self_play_dataset, load_verified_checkpoint, normalized_prior_entropy,
    run_eval_ablation, save_verified_checkpoint, summarize_dataset_split, train_policy_value_net,
    CurriculumSchedule, PriorConfig, TdLearnerConfig,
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

    let mut net_td = train_policy_value_net("td-test", 202, &train, &holdout, &sha, 4, 2, 2, 0.015);
    let td_summary = fine_tune_value_td_lambda(&mut net_td, &train, TdLearnerConfig::default());
    assert_eq!(td_summary.epoch_stats.len(), 6);
    assert!(td_summary.final_mse.is_finite());

    let calib = evaluate_value_calibration(&net_td, &holdout, 5);
    assert!(!calib.bins.is_empty());
    assert!(calib.learned_brier_score.is_finite());

    let swap2 = RuleProfile::from_id(RuleProfileId::StandardSwap2);
    let mut b = Board::for_profile(&swap2).unwrap();
    b.place_stone(Coord::new(7, 7), Color::Black).unwrap();
    b.place_stone(Coord::new(7, 8), Color::White).unwrap();
    let priors = compute_move_priors(&mut b, &swap2, Color::Black, Some(&net_td), PriorConfig::default());
    assert!(!priors.is_empty());
    let ent = normalized_prior_entropy(&priors);
    assert!(ent >= 0.0 && ent <= 1.0001);

    let v2 = evaluate_tactical_v2(&mut b, &swap2, Color::Black);
    assert!(v2.own_pattern_pressure_cp >= 0);

    let (c_train, c_hold, c_stats) =
        generate_mixed_profile_curriculum(&CurriculumSchedule {
            games_per_profile: 2,
            max_plies_per_game: 16,
            ..Default::default()
        });
    assert_eq!(c_stats.total_games, 8);
    assert!(c_train.len() + c_hold.len() > 20);

    let diag = diagnose_training_samples(&c_train);
    assert!(diag.sample_count > 10);

    let drift = compare_model_weights(&net_td, &net_td);
    assert!(drift.policy_l2_distance < 1e-6);

    let tmp_ckpt = std::env::temp_dir().join(format!("ff_ckpt_{}.json", std::process::id()));
    let saved_sha = save_verified_checkpoint(&net_td, &tmp_ckpt).unwrap();
    let loaded = load_verified_checkpoint(&tmp_ckpt).unwrap();
    assert_eq!(loaded.weights_sha256, saved_sha);
    let _ = std::fs::remove_file(&tmp_ckpt);

    let bal = evaluate_opening_balance_table(&mut b, &swap2, Some(&loaded), 6);
    assert!(!bal.most_balanced_proposals.is_empty());
}
