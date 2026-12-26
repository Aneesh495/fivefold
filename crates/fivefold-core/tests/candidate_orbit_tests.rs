use fivefold_core::{describe_candidate_orbits, Board, Color, Coord, WinRule};
use std::collections::BTreeSet;

fn empty_board() -> Board {
    Board::new(5, WinRule::FiveOrMore, WinRule::FiveOrMore).unwrap()
}

fn check_partition(board: &Board, candidates: &[Coord]) {
    let report = describe_candidate_orbits(board, candidates).unwrap();
    let flat = report.orbits.iter().flatten().copied().collect::<Vec<_>>();
    assert_eq!(flat.len(), candidates.len());
    assert_eq!(flat.into_iter().collect::<BTreeSet<_>>(), candidates.iter().copied().collect());
    assert_eq!(report.fixed_counts.iter().sum::<usize>(), report.stabilizer.len() * report.orbits.len());
    let mut unseen = candidates.iter().copied().collect::<BTreeSet<_>>();
    for orbit in &report.orbits {
        let mut connected = BTreeSet::from([orbit[0]]);
        let mut todo = vec![orbit[0]];
        while let Some(point) = todo.pop() {
            for &sym in &report.stabilizer {
                let next = sym.apply(point, board.size());
                if connected.insert(next) { todo.push(next); }
            }
        }
        assert_eq!(connected.iter().copied().collect::<Vec<_>>(), *orbit);
        for item in orbit { assert!(unseen.remove(item)); }
    }
    assert!(unseen.is_empty());
}

#[test]
fn candidate_orbits_respect_color_and_candidate_set_stabilizers() {
    let mut board = empty_board();
    let all = (0..25).map(|i| Coord::from_index(i, 5)).collect::<Vec<_>>();
    let empty = describe_candidate_orbits(&board, &all).unwrap();
    assert_eq!((empty.stabilizer.len(), empty.orbits.len()), (8, 6));
    check_partition(&board, &all);

    let pair = [Coord::new(0,0), Coord::new(0,4)];
    let restricted = describe_candidate_orbits(&board, &pair).unwrap();
    assert_eq!((restricted.stabilizer.len(), restricted.orbits.len()), (2, 1));
    assert_eq!(restricted.orbits, vec![pair.to_vec()]);

    board.place_stone(Coord::new(0,0), Color::Black).unwrap();
    board.place_stone(Coord::new(0,4), Color::White).unwrap();
    let eligible = all.into_iter().filter(|&p| board.get(p).is_empty()).collect::<Vec<_>>();
    let asymmetric = describe_candidate_orbits(&board, &eligible).unwrap();
    assert_eq!((asymmetric.stabilizer.len(), asymmetric.orbits.len()), (1, 23));
    check_partition(&board, &eligible);
    assert!(describe_candidate_orbits(&board, &[Coord::new(0,0)]).is_none());
    assert!(describe_candidate_orbits(&board, &[Coord::new(5,0)]).is_none());
    assert!(describe_candidate_orbits(&board, &[Coord::new(2,2), Coord::new(2,2)]).is_none());
}

#[test]
fn candidate_orbits_match_component_oracle_for_all_central_masks() {
    let board = empty_board();
    let central = (1..4).flat_map(|r| (1..4).map(move |c| Coord::new(r,c))).collect::<Vec<_>>();
    for mask in 0..512 {
        let set = central.iter().enumerate().filter_map(|(i,&p)| ((mask >> i) & 1 == 1).then_some(p)).collect::<Vec<_>>();
        check_partition(&board,&set);
    }
}
