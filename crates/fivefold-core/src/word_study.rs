//! Standalone finite forbidden-word mathematics over artificial integer symbols.
//! This module does not consume game state or determine actual game moves.

use std::collections::BTreeSet;

/// Validated deterministic prefix automaton. Missing edges reject a word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordAutomaton {
    alphabet: u8,
    prefixes: Vec<Vec<u8>>,
    transitions: Vec<Vec<Option<usize>>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordStudyError {
    Domain,
}

impl WordAutomaton {
    /// Build all proper forbidden-word prefixes, including the empty word.
    /// A symbol extension rejects when any forbidden suffix is completed;
    /// otherwise it retains the longest suffix that is a proper prefix.
    pub fn new(alphabet: u8, patterns: &[Vec<u8>]) -> Result<Self, WordStudyError> {
        if !(2..=4).contains(&alphabet)
            || patterns.len() > 16
            || patterns.iter().any(|p| {
                p.is_empty() || p.len() > 8 || p.iter().any(|&symbol| symbol >= alphabet)
            })
        {
            return Err(WordStudyError::Domain);
        }
        let mut prefix_set = BTreeSet::new();
        prefix_set.insert(Vec::new());
        for pattern in patterns {
            for len in 1..pattern.len() {
                prefix_set.insert(pattern[..len].to_vec());
            }
        }
        let prefixes: Vec<_> = prefix_set.into_iter().collect();
        let transitions = prefixes
            .iter()
            .map(|prefix| {
                (0..alphabet)
                    .map(|symbol| {
                        let mut extended = prefix.clone();
                        extended.push(symbol);
                        if patterns.iter().any(|p| extended.ends_with(p)) {
                            return None;
                        }
                        prefixes
                            .iter()
                            .enumerate()
                            .filter(|(_, candidate)| extended.ends_with(candidate))
                            .max_by_key(|(_, candidate)| candidate.len())
                            .map(|(index, _)| index)
                    })
                    .collect()
            })
            .collect();
        Ok(Self {
            alphabet,
            prefixes,
            transitions,
        })
    }

    pub fn state_count(&self) -> usize {
        self.prefixes.len()
    }

    /// True if the complete synthetic word avoids every forbidden pattern.
    pub fn accepts(&self, word: &[u8]) -> bool {
        let mut state = 0;
        for &symbol in word {
            match self.transitions[state].get(symbol as usize).copied().flatten() {
                Some(next) => state = next,
                None => return false,
            }
        }
        true
    }

    /// Coefficient k counts accepted words with exactly k occurrences of
    /// the distinguished symbol. Integers remain exact since length <=60
    /// and alphabet <=4 bound every count by 4^60 < 2^128.
    pub fn count_polynomial(
        &self,
        length: usize,
        distinguished: u8,
    ) -> Result<Vec<u128>, WordStudyError> {
        if length > 60 || distinguished >= self.alphabet {
            return Err(WordStudyError::Domain);
        }
        let mut current = vec![vec![0_u128; length + 1]; self.state_count()];
        current[0][0] = 1;
        for step in 0..length {
            let mut next = vec![vec![0_u128; length + 1]; self.state_count()];
            for (state, row) in current.iter().enumerate() {
                for (symbol, edge) in self.transitions[state].iter().enumerate() {
                    if let Some(target) = edge {
                        let increment = usize::from(symbol == distinguished as usize);
                        for k in 0..=step {
                            next[*target][k + increment] += row[k];
                        }
                    }
                }
            }
            current = next;
        }
        let mut result = vec![0_u128; length + 1];
        for row in current {
            for (k, count) in row.into_iter().enumerate() {
                result[k] += count;
            }
        }
        Ok(result)
    }
    /// A completion table indexed by remaining length, state, and remaining
    /// distinguished-symbol count. Every cell is bounded by 4^60.
    fn suffix_counts(
        &self,
        length: usize,
        distinguished: u8,
        occurrences: usize,
    ) -> Result<Vec<Vec<Vec<u128>>>, WordStudyError> {
        if length > 60 || distinguished >= self.alphabet || occurrences > length {
            return Err(WordStudyError::Domain);
        }
        let mut table = vec![vec![vec![0_u128; occurrences + 1]; self.state_count()]; length + 1];
        for row in &mut table[0] {
            row[0] = 1;
        }
        for remaining in 1..=length {
            let (earlier, later) = table.split_at_mut(remaining);
            let prior = &earlier[remaining - 1];
            for (state, row) in later[0].iter_mut().enumerate() {
                for (symbol, edge) in self.transitions[state].iter().enumerate() {
                    if let Some(next) = edge {
                        let increment = usize::from(symbol == distinguished as usize);
                        for count in increment..=occurrences.min(remaining) {
                            row[count] += prior[*next][count - increment];
                        }
                    }
                }
            }
        }
        Ok(table)
    }

    /// Zero-based lexicographic rank within an exact length and occurrence
    /// class. Rejected words or a wrong occurrence count return no rank.
    pub fn rank_word(
        &self,
        word: &[u8],
        distinguished: u8,
        occurrences: usize,
    ) -> Result<Option<u128>, WordStudyError> {
        let table = self.suffix_counts(word.len(), distinguished, occurrences)?;
        if !self.accepts(word)
            || word.iter().filter(|&&symbol| symbol == distinguished).count() != occurrences
        {
            return Ok(None);
        }
        let mut state = 0;
        let mut count = occurrences;
        let mut rank = 0;
        for (position, &actual) in word.iter().enumerate() {
            let remaining = word.len() - position - 1;
            for symbol in 0..actual {
                let increment = usize::from(symbol == distinguished);
                if count >= increment {
                    if let Some(next) = self.transitions[state][symbol as usize] {
                        rank += table[remaining][next][count - increment];
                    }
                }
            }
            // Acceptance above proves the edge exists and the count fits.
            state = self.transitions[state][actual as usize].unwrap();
            count -= usize::from(actual == distinguished);
        }
        Ok(Some(rank))
    }

    /// Inverse lexicographic rank by subtracting complete branch masses.
    /// Ranks outside the exact class return no word rather than a partial one.
    pub fn unrank_word(
        &self,
        length: usize,
        distinguished: u8,
        occurrences: usize,
        mut rank: u128,
    ) -> Result<Option<Vec<u8>>, WordStudyError> {
        let table = self.suffix_counts(length, distinguished, occurrences)?;
        if rank >= table[length][0][occurrences] {
            return Ok(None);
        }
        let mut state = 0;
        let mut count = occurrences;
        let mut word = Vec::with_capacity(length);
        for remaining in (0..length).rev() {
            let mut selected = None;
            for symbol in 0..self.alphabet {
                let increment = usize::from(symbol == distinguished);
                if count < increment {
                    continue;
                }
                if let Some(next) = self.transitions[state][symbol as usize] {
                    let mass = table[remaining][next][count - increment];
                    if rank < mass {
                        selected = Some((symbol, next, increment));
                        break;
                    }
                    rank -= mass;
                }
            }
            let (symbol, next, increment) = selected.ok_or(WordStudyError::Domain)?;
            word.push(symbol);
            state = next;
            count -= increment;
        }
        Ok(Some(word))
    }

}

/// Complete finite-state and coefficient-stage witness for one synthetic
/// instance. The verifier checks every state, edge, and coefficient.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordCertificate {
    pub alphabet: u8,
    pub patterns: Vec<Vec<u8>>,
    pub length: usize,
    pub distinguished: u8,
    pub prefixes: Vec<Vec<u8>>,
    pub transitions: Vec<Vec<Option<usize>>>,
    pub stages: Vec<Vec<Vec<u128>>>,
}

impl WordCertificate {
    pub fn produce(
        alphabet: u8,
        patterns: &[Vec<u8>],
        length: usize,
        distinguished: u8,
    ) -> Result<Self, WordStudyError> {
        let automaton = WordAutomaton::new(alphabet, patterns)?;
        if length > 60 || distinguished >= alphabet {
            return Err(WordStudyError::Domain);
        }
        let mut canonical = patterns.to_vec();
        canonical.sort();
        canonical.dedup();
        let mut stages = vec![vec![vec![0_u128; length + 1]; automaton.state_count()]];
        stages[0][0][0] = 1;
        for step in 0..length {
            let mut row = vec![vec![0_u128; length + 1]; automaton.state_count()];
            for (state, counts) in stages[step].iter().enumerate() {
                for (symbol, edge) in automaton.transitions[state].iter().enumerate() {
                    if let Some(next) = edge {
                        let increment = usize::from(symbol == distinguished as usize);
                        for count in 0..=step {
                            row[*next][count + increment] += counts[count];
                        }
                    }
                }
            }
            stages.push(row);
        }
        Ok(Self {
            alphabet,
            patterns: canonical,
            length,
            distinguished,
            prefixes: automaton.prefixes,
            transitions: automaton.transitions,
            stages,
        })
    }

    /// Verify the declared finite instance without invoking the automaton
    /// constructor or polynomial producer. Enumerate all literal candidate
    /// suffixes, then reconstruct each coefficient from incoming transitions.
    pub fn verify(&self) -> Result<Vec<u128>, WordStudyError> {
        if !(2..=4).contains(&self.alphabet)
            || self.patterns.len() > 16
            || self.length > 60
            || self.distinguished >= self.alphabet
            || self.patterns.windows(2).any(|p| p[0] >= p[1])
            || self.patterns.iter().any(|p| {
                p.is_empty() || p.len() > 8 || p.iter().any(|&symbol| symbol >= self.alphabet)
            })
        {
            return Err(WordStudyError::Domain);
        }
        let mut prefixes = vec![Vec::new()];
        for pattern in &self.patterns {
            for len in 1..pattern.len() {
                let candidate = pattern[..len].to_vec();
                if !prefixes.contains(&candidate) {
                    prefixes.push(candidate);
                }
            }
        }
        prefixes.sort();
        let size = prefixes.len();
        let width = self.length + 1;
        if self.prefixes != prefixes
            || self.transitions.len() != size
            || self.transitions.iter().any(|row| row.len() != self.alphabet as usize)
            || self.stages.len() != width
            || self.stages.iter().any(|stage| {
                stage.len() != size || stage.iter().any(|row| row.len() != width)
            })
        {
            return Err(WordStudyError::Domain);
        }
        for (state, prefix) in prefixes.iter().enumerate() {
            for symbol in 0..self.alphabet {
                let mut word = prefix.clone();
                word.push(symbol);
                let mut expected = None;
                let blocked = self.patterns.iter().any(|pattern| {
                    pattern.len() <= word.len()
                        && word[word.len() - pattern.len()..] == pattern[..]
                });
                if !blocked {
                    for offset in 0..=word.len() {
                        if let Ok(index) = prefixes.binary_search(&word[offset..].to_vec()) {
                            expected = Some(index);
                            break;
                        }
                    }
                }
                if self.transitions[state][symbol as usize] != expected {
                    return Err(WordStudyError::Domain);
                }
            }
        }
        let mut initial = vec![vec![0_u128; width]; size];
        initial[0][0] = 1;
        if self.stages[0] != initial {
            return Err(WordStudyError::Domain);
        }
        // Incoming edge sets are independently assembled from the checked
        // table. Each next coefficient is the sum over its predecessor
        // cells, not a write-based replay of the producer.
        let mut incoming = vec![Vec::new(); size];
        for (state, row) in self.transitions.iter().enumerate() {
            for (symbol, edge) in row.iter().enumerate() {
                if let Some(next) = edge {
                    incoming[*next].push((state, usize::from(symbol == self.distinguished as usize)));
                }
            }
        }
        for step in 1..=self.length {
            for (state, predecessors) in incoming.iter().enumerate() {
                for k in 0..width {
                    let mut expected = 0_u128;
                    if k <= step {
                        for &(previous, increment) in predecessors {
                            if k >= increment {
                                expected += self.stages[step - 1][previous][k - increment];
                            }
                        }
                    }
                    if self.stages[step][state][k] != expected {
                        return Err(WordStudyError::Domain);
                    }
                }
            }
        }
        let mut result = vec![0_u128; width];
        for row in &self.stages[self.length] {
            for (k, mass) in row.iter().enumerate() {
                result[k] += mass;
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn literal_words(alphabet: u8, length: usize, patterns: &[Vec<u8>]) -> Vec<Vec<u8>> {
        let mut result = Vec::new();
        for mut code in 0..usize::from(alphabet).pow(length as u32) {
            let mut word = vec![0; length];
            for symbol in word.iter_mut().rev() {
                *symbol = (code % usize::from(alphabet)) as u8;
                code /= usize::from(alphabet);
            }
            if !patterns.iter().any(|p| word.windows(p.len()).any(|q| q == p)) {
                result.push(word);
            }
        }
        result
    }

    #[test]
    fn finite_word_polynomials_match_literal_enumeration() {
        let pairs = [vec![0, 0], vec![0, 1], vec![1, 0], vec![1, 1]];
        for mask in 0..16 {
            let patterns: Vec<_> = pairs
                .iter()
                .enumerate()
                .filter(|(i, _)| mask & (1 << i) != 0)
                .map(|(_, p)| p.clone())
                .collect();
            let automaton = WordAutomaton::new(2, &patterns).unwrap();
            for length in 0..=8 {
                let words = literal_words(2, length, &patterns);
                let all = literal_words(2, length, &[]);
                for word in all {
                    assert_eq!(automaton.accepts(&word), words.contains(&word));
                }
                let mut expected = vec![0; length + 1];
                for word in words {
                    expected[word.iter().filter(|&&x| x == 1).count()] += 1;
                }
                assert_eq!(automaton.count_polynomial(length, 1).unwrap(), expected);
            }
        }
        let patterns = vec![vec![0, 1, 0], vec![1, 2, 1], vec![2, 2]];
        let automaton = WordAutomaton::new(3, &patterns).unwrap();
        for length in 0..=7 {
            for distinguished in 0..3 {
                let mut expected = vec![0; length + 1];
                for word in literal_words(3, length, &patterns) {
                    expected[word.iter().filter(|&&x| x == distinguished).count()] += 1;
                }
                assert_eq!(automaton.count_polynomial(length, distinguished).unwrap(), expected);
            }
        }
    }

    #[test]
    fn exact_large_counts_and_invalid_domains() {
        let free = WordAutomaton::new(4, &[]).unwrap();
        let counts = free.count_polynomial(60, 2).unwrap();
        assert_eq!(counts.iter().sum::<u128>(), 4_u128.pow(60));
        assert_eq!(counts[0], 3_u128.pow(60));
        assert_eq!(counts[60], 1);

        let avoid = WordAutomaton::new(2, &[vec![1, 1]]).unwrap();
        let mut a = 1_u128;
        let mut b = 2_u128;
        for _ in 1..60 {
            (a, b) = (b, a + b);
        }
        assert_eq!(avoid.count_polynomial(60, 1).unwrap().iter().sum::<u128>(), b);
        assert_eq!(avoid.count_polynomial(60, 1).unwrap()[31], 0);
        assert!(!avoid.accepts(&[2]));
        assert!(avoid.count_polynomial(61, 0).is_err());
        assert!(avoid.count_polynomial(2, 2).is_err());
        assert!(WordAutomaton::new(1, &[]).is_err());
        assert!(WordAutomaton::new(2, &[vec![]]).is_err());
        assert!(WordAutomaton::new(2, &[vec![2]]).is_err());
        assert!(WordAutomaton::new(2, &[vec![0; 9]]).is_err());
        assert_eq!(WordAutomaton::new(2, &[vec![0, 1], vec![1, 0]]).unwrap(),
                   WordAutomaton::new(2, &[vec![1, 0], vec![0, 1], vec![1, 0]]).unwrap());
    }
    #[test]
    fn conditioned_rank_unrank_matches_literal_ordinal() {
        let families = [
            (2, vec![vec![0, 1], vec![1, 1, 0]]),
            (2, vec![vec![0, 0], vec![1, 0, 1]]),
            (3, vec![vec![0, 1, 0], vec![2, 2]]),
            (3, vec![]),
        ];
        for (alphabet, patterns) in families {
            let automaton = WordAutomaton::new(alphabet, &patterns).unwrap();
            for length in 0..=6 {
                let words = literal_words(alphabet, length, &patterns);
                for distinguished in 0..alphabet {
                    for count in 0..=length {
                        let selected: Vec<_> = words
                            .iter()
                            .filter(|word| word.iter().filter(|&&x| x == distinguished).count() == count)
                            .collect();
                        for (rank, word) in selected.iter().enumerate() {
                            assert_eq!(
                                automaton.rank_word(word, distinguished, count).unwrap(),
                                Some(rank as u128)
                            );
                            assert_eq!(
                                automaton.unrank_word(length, distinguished, count, rank as u128).unwrap(),
                                Some((*word).to_vec())
                            );
                        }
                        assert_eq!(
                            automaton.unrank_word(length, distinguished, count, selected.len() as u128).unwrap(),
                            None
                        );
                    }
                }
            }
        }
        let avoid = WordAutomaton::new(2, &[vec![1, 1]]).unwrap();
        assert_eq!(avoid.rank_word(&[1, 1], 1, 2).unwrap(), None);
        assert_eq!(avoid.rank_word(&[0, 1], 1, 0).unwrap(), None);
        assert!(avoid.unrank_word(2, 1, 3, 0).is_err());
    }

    #[test]
    fn large_conditioned_ranks_have_exact_inverse() {
        let free = WordAutomaton::new(4, &[]).unwrap();
        let mass = free.count_polynomial(60, 2).unwrap()[30];
        assert!(mass > u64::MAX as u128);
        for rank in [0, 1, mass / 2, mass - 2, mass - 1] {
            let word = free.unrank_word(60, 2, 30, rank).unwrap().unwrap();
            assert_eq!(free.rank_word(&word, 2, 30).unwrap(), Some(rank));
        }
        assert_eq!(free.unrank_word(60, 2, 30, mass).unwrap(), None);
    }

    #[test]
    fn detached_word_certificate_matches_independent_literal_counts() {
        let families = [
            vec![],
            vec![vec![1]],
            vec![vec![0, 1], vec![1, 1, 0], vec![0, 1]],
            vec![vec![0, 1, 0], vec![2, 2]],
        ];
        for patterns in families {
            for length in 0..=7 {
                for distinguished in 0..3 {
                    let proof = WordCertificate::produce(3, &patterns, length, distinguished).unwrap();
                    let mut expected = vec![0; length + 1];
                    for word in literal_words(3, length, &patterns) {
                        expected[word.iter().filter(|&&symbol| symbol == distinguished).count()] += 1;
                    }
                    assert_eq!(proof.verify().unwrap(), expected);
                    // Literal accepted prefixes exercise every state and
                    // stage, not merely the terminal coefficient totals.
                    for step in 0..=length {
                        let mut literal = vec![vec![0_u128; length + 1]; proof.prefixes.len()];
                        for word in literal_words(3, step, &patterns) {
                            let state = proof.prefixes.iter().enumerate()
                                .filter(|(_, prefix)| word.ends_with(prefix))
                                .max_by_key(|(_, prefix)| prefix.len()).unwrap().0;
                            let count = word.iter().filter(|&&symbol| symbol == distinguished).count();
                            literal[state][count] += 1;
                        }
                        assert_eq!(proof.stages[step], literal);
                    }
                }
            }
        }
        let proof = WordCertificate::produce(4, &[], 60, 2).unwrap();
        assert_eq!(proof.verify().unwrap().iter().sum::<u128>(), 4_u128.pow(60));
    }

    #[test]
    fn detached_word_certificate_rejects_altered_claims() {
        let proof = WordCertificate::produce(3, &[vec![0, 1], vec![2, 2]], 5, 1).unwrap();
        let mut bad = proof.clone();
        bad.prefixes.push(vec![0, 1]);
        assert!(bad.verify().is_err());
        let mut bad = proof.clone();
        bad.transitions[0][0] = None;
        assert!(bad.verify().is_err());
        let mut bad = proof.clone();
        bad.transitions[0][0] = Some(usize::MAX);
        assert!(bad.verify().is_err());
        let mut bad = proof.clone();
        bad.patterns.reverse();
        assert!(bad.verify().is_err());
        let mut bad = proof.clone();
        bad.stages[0][0][0] = 2;
        assert!(bad.verify().is_err());
        let mut bad = proof.clone();
        bad.stages[2][0][0] = u128::MAX;
        assert!(bad.verify().is_err());
        let mut bad = proof.clone();
        bad.stages[5].pop();
        assert!(bad.verify().is_err());
        let mut bad = proof.clone();
        bad.stages[5][0][0] += 1;
        assert!(bad.verify().is_err());
    }

}


/// Constructive bijection for maximum strict adjacent descents of
/// synthetic multiset words on four labels. Split a word into maximal
/// strictly decreasing runs. A class of size M=max(counts) requires
/// at least M runs, so n-M descents is the maximum. At the maximum,
/// each label occurs in a subset of the M runs. The largest class
/// occurs in every run; that common label guarantees non-descending
/// boundaries when each run is written in decreasing order.
///
/// Mixed-radix order on the four run subsets (not word lexicographic).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaximumDescentWords {
    counts: [u8; 4],
    runs: u8,
    length: usize,
    radices: [u128; 4],
}

fn choose_runs(n: u8, k: u8) -> u128 {
    if k > n {
        return 0;
    }
    let mut value = 1_u128;
    for i in 1..=k {
        value = value * u128::from(n - k + i) / u128::from(i);
    }
    value
}

fn run_subset_rank(mask: u64, runs: u8, mut remaining: u8) -> u128 {
    let mut rank = 0;
    for index in 0..runs {
        if mask & (1_u64 << index) != 0 {
            remaining -= 1;
        } else if remaining > 0 {
            rank += choose_runs(runs - index - 1, remaining - 1);
        }
    }
    rank
}

fn run_subset_unrank(runs: u8, mut remaining: u8, mut rank: u128) -> u64 {
    let mut mask = 0;
    for index in 0..runs {
        if remaining == 0 {
            break;
        }
        let mass = choose_runs(runs - index - 1, remaining - 1);
        if rank < mass {
            mask |= 1_u64 << index;
            remaining -= 1;
        } else {
            rank -= mass;
        }
    }
    mask
}

impl MaximumDescentWords {
    pub fn new(counts: [u8; 4]) -> Result<Self, WordStudyError> {
        let length: usize = counts.iter().map(|&c| usize::from(c)).sum();
        if length > 60 {
            return Err(WordStudyError::Domain);
        }
        let runs = *counts.iter().max().unwrap();
        let radices = counts.map(|c| choose_runs(runs, c));
        Ok(Self { counts, runs, length, radices })
    }

    pub fn maximum_descents(&self) -> usize {
        self.length - usize::from(self.runs)
    }

    /// Exact population: each label independently chooses its occupied runs.
    /// The bijection bounds this product by 4^60, below u128 capacity.
    pub fn count(&self) -> u128 {
        self.radices.iter().product()
    }

    pub fn rank(&self, word: &[u8]) -> Option<u128> {
        if word.len() != self.length {
            return None;
        }
        if word.is_empty() {
            return Some(0);
        }
        let mut actual = [0_u8; 4];
        let mut masks = [0_u64; 4];
        let mut run = 0;
        let mut previous = None;
        for &symbol in word {
            let i = usize::from(symbol);
            if i >= actual.len() {
                return None;
            }
            if previous.is_some_and(|p| p <= symbol) {
                run += 1;
            }
            if run >= self.runs {
                return None;
            }
            actual[i] += 1;
            masks[i] |= 1_u64 << run;
            previous = Some(symbol);
        }
        if actual != self.counts || run + 1 != self.runs {
            return None;
        }
        let mut rank = 0_u128;
        for (i, &mask) in masks.iter().enumerate() {
            rank = rank * self.radices[i] + run_subset_rank(mask, self.runs, self.counts[i]);
        }
        Some(rank)
    }

    pub fn unrank(&self, mut rank: u128) -> Option<Vec<u8>> {
        if rank >= self.count() {
            return None;
        }
        let mut masks = [0_u64; 4];
        for i in (0..4).rev() {
            let digit = rank % self.radices[i];
            rank /= self.radices[i];
            masks[i] = run_subset_unrank(self.runs, self.counts[i], digit);
        }
        let mut word = Vec::with_capacity(self.length);
        for run in 0..self.runs {
            for symbol in (0..4).rev() {
                if masks[symbol] & (1_u64 << run) != 0 {
                    word.push(symbol as u8);
                }
            }
        }
        Some(word)
    }
}

#[cfg(test)]
mod maximum_descent_tests {
    use super::*;

    fn literal_words(counts: &mut [u8; 4], current: &mut Vec<u8>, out: &mut Vec<Vec<u8>>) {
        if counts.iter().all(|&x| x == 0) {
            out.push(current.clone());
            return;
        }
        for i in 0..counts.len() {
            if counts[i] > 0 {
                counts[i] -= 1;
                current.push(i as u8);
                literal_words(counts, current, out);
                current.pop();
                counts[i] += 1;
            }
        }
    }

    fn descents(word: &[u8]) -> usize {
        word.windows(2).filter(|w| w[0] > w[1]).count()
    }

    #[test]
    fn maximum_descent_run_bijection_matches_1512_literal_words() {
        let mut cases = 0;
        let mut max_words = 0;
        let mut all_words = 0;
        for a in 0..=8 {
            for b in 0..=8 - a {
                for c in 0..=8 - a - b {
                    let counts = [a, b, c, 0];
                    let study = MaximumDescentWords::new(counts).unwrap();
                    let mut words = Vec::new();
                    literal_words(&mut counts.clone(), &mut Vec::new(), &mut words);
                    let max = words.iter().map(|w| descents(w)).max().unwrap();
                    let mut seen = BTreeSet::new();
                    all_words += words.len();
                    cases += 1;
                    for word in words {
                        if descents(&word) == max {
                            let rank = study.rank(&word).unwrap();
                            assert!(seen.insert(rank));
                            assert_eq!(study.unrank(rank), Some(word));
                            max_words += 1;
                        } else {
                            assert_eq!(study.rank(&word), None);
                        }
                    }
                    assert_eq!(study.maximum_descents(), max);
                    assert_eq!(study.count(), seen.len() as u128);
                    assert!(study.unrank(study.count()).is_none());
                    assert_eq!(seen.iter().copied().collect::<Vec<_>>(), (0..study.count()).collect::<Vec<_>>());
                }
            }
        }
        assert_eq!((cases, all_words, max_words), (165, 9841, 1512));
        let hard = MaximumDescentWords::new([20, 10, 10, 10]).unwrap();
        assert_eq!(hard.count(), 6_306_605_327_953_216);
        for rank in [0, hard.count() / 2, hard.count() - 1] {
            let word = hard.unrank(rank).unwrap();
            assert_eq!(descents(&word), 30);
            assert_eq!(hard.rank(&word), Some(rank));
        }
        assert!(MaximumDescentWords::new([60, 1, 0, 0]).is_err());
        assert_eq!(MaximumDescentWords::new([1, 0, 0, 0]).unwrap().rank(&[4]), None);
        assert_eq!(MaximumDescentWords::new([0; 4]).unwrap().unrank(0), Some(vec![]));
    }
}

    
/// Lexicographic rank/select in a finite synthetic multiset fiber with
/// both a fixed number of strict descents and strict inversions.
/// This is separate from the maximum-descent run bijection: here the
/// two exact statistics constrain each prefix extension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JointStatisticWords {
    counts: [u8; 4],
    length: usize,
    descents: usize,
    inversions: usize,
}

type JointState = ([u8; 4], Option<u8>, usize, usize);
type JointMemo = std::collections::BTreeMap<JointState, u128>;

impl JointStatisticWords {
    pub fn new(counts: [u8; 4], descents: usize, inversions: usize)
        -> Result<Self, WordStudyError>
    {
        let length = counts.iter().map(|&x| usize::from(x)).sum::<usize>();
        let pairs = counts.iter().enumerate().map(|(i, &x)|
            usize::from(x) * counts[i+1..].iter().map(|&y| usize::from(y)).sum::<usize>()
        ).sum::<usize>();
        if length > 12 || descents > length - usize::from(*counts.iter().max().unwrap())
            || inversions > pairs
        {
            return Err(WordStudyError::Domain);
        }
        Ok(Self { counts, length, descents, inversions })
    }

    fn start(&self) -> JointState {
        (self.counts, None, self.descents, self.inversions)
    }

    fn extend(&self, state: JointState, j: u8) -> Option<JointState> {
        let (mut rem, last, d, i) = state;
        let k = usize::from(j);
        if k >= 4 || rem[k] == 0 {
            return None;
        }
        let delta_d = if last.is_some_and(|x| x > j) { 1 } else { 0 };
        let delta_i = (k+1..4).map(|x| usize::from(self.counts[x] - rem[x])).sum::<usize>();
        rem[k] -= 1;
        Some((rem, Some(j), d.checked_sub(delta_d)?, i.checked_sub(delta_i)?))
    }

    fn completions(&self, state: JointState, memo: &mut JointMemo) -> u128 {
        if let Some(&v) = memo.get(&state) {
            return v;
        }
        let (rem, _, d, i) = state;
        let value = if rem == [0; 4] {
            if d == 0 && i == 0 { 1 } else { 0 }
        } else {
            (0..4).filter_map(|j| self.extend(state, j))
                .map(|next| self.completions(next, memo)).sum()
        };
        memo.insert(state, value);
        value
    }

    pub fn count(&self) -> u128 {
        self.completions(self.start(), &mut JointMemo::new())
    }

    pub fn rank(&self, word: &[u8]) -> Option<u128> {
        if word.len() != self.length { return None; }
        let mut state = self.start();
        let mut memo = JointMemo::new();
        let mut rank = 0;
        for &symbol in word {
            let next = self.extend(state, symbol)?;
            for j in 0..symbol {
                if let Some(earlier) = self.extend(state, j) {
                    rank += self.completions(earlier, &mut memo);
                }
            }
            state = next;
        }
        (state.0 == [0; 4] && state.2 == 0 && state.3 == 0).then_some(rank)
    }

    pub fn unrank(&self, mut rank: u128) -> Option<Vec<u8>> {
        let mut memo = JointMemo::new();
        let mut state = self.start();
        if rank >= self.completions(state, &mut memo) { return None; }
        let mut word = Vec::with_capacity(self.length);
        while word.len() < self.length {
            let mut selected = None;
            for j in 0..4 {
                if let Some(next) = self.extend(state, j) {
                    let mass = self.completions(next, &mut memo);
                    if rank < mass {
                        selected = Some((j, next));
                        break;
                    }
                    rank -= mass;
                }
            }
            let (j, next) = selected?;
            word.push(j);
            state = next;
        }
        Some(word)
    }
}

#[cfg(test)]
mod joint_statistic_tests {
    use super::*;
    use std::collections::BTreeMap;

    fn statistic(word: &[u8]) -> (usize, usize) {
        let d = word.windows(2).filter(|w| w[0] > w[1]).count();
        let i = word.iter().enumerate().map(|(k, x)| word[k+1..].iter()
            .filter(|y| x > *y).count()).sum();
        (d, i)
    }

    fn literal(rem: &mut [u8;4], word: &mut Vec<u8>, out: &mut BTreeMap<(usize,usize),Vec<Vec<u8>>>) {
        if *rem == [0;4] {
            out.entry(statistic(word)).or_default().push(word.clone());
        } else {
            for j in 0..4 {
                if rem[j] > 0 {
                    rem[j] -= 1;
                    word.push(j as u8);
                    literal(rem,word,out);
                    word.pop();
                    rem[j] += 1;
                }
            }
        }
    }

    #[test]
    fn exact_joint_fiber_rank_select_matches_9841_literal_words() {
        let mut total = 0;
        for a in 0..=8 {
            for b in 0..=8-a {
                for c in 0..=8-a-b {
                    let counts = [a,b,c,0];
                    let mut fibers = BTreeMap::new();
                    literal(&mut counts.clone(), &mut Vec::new(), &mut fibers);
                    for ((d,i), words) in fibers {
                        let study = JointStatisticWords::new(counts,d,i).unwrap();
                        assert_eq!(study.count(), words.len() as u128);
                        for (r,w) in words.iter().enumerate() {
                            assert_eq!(study.rank(w), Some(r as u128));
                            assert_eq!(study.unrank(r as u128).as_ref(), Some(w));
                            total += 1;
                        }
                        assert!(study.unrank(study.count()).is_none());
                    }
                }
            }
        }
        assert_eq!(total,9841);
        let hard = JointStatisticWords::new([3,3,3,3],5,27).unwrap();
        assert_eq!(hard.count(),7691);
        for r in [0,3845,7690] {
            let w = hard.unrank(r).unwrap();
            assert_eq!(statistic(&w),(5,27));
            assert_eq!(hard.rank(&w),Some(r));
        }
        assert!(hard.rank(&[4;12]).is_none());
        assert!(JointStatisticWords::new([13,0,0,0],0,0).is_err());
        let impossible = JointStatisticWords::new([1,1,0,0],0,1).unwrap();
        assert_eq!(impossible.count(),0);
        assert!(impossible.unrank(0).is_none());
        assert!(impossible.rank(&[1,0]).is_none());
        assert_eq!(JointStatisticWords::new([0;4],0,0).unwrap().unrank(0),Some(vec![]));
    }
}


// Exact counts of artificial binary words conditioned on both symbol
// populations and separate longest-run upper bounds. A word alternates
// positive-length zero and one runs, so a pair of composition counts
// determines its population; equal positive run counts admit two starts.
pub fn binary_run_cap_count(
    zeros: u8, ones: u8, zero_cap: u8, one_cap: u8,
) -> Result<u128, WordStudyError> {
    let (a,b,x,y) = (zeros as usize,ones as usize,zero_cap as usize,one_cap as usize);
    if a+b > 60 || x > 60 || y > 60 {
        return Err(WordStudyError::Domain);
    }
    if a+b == 0 { return Ok(1); }
    fn compositions(n: usize, cap: usize) -> Vec<u128> {
        let mut dp = vec![vec![0u128; n+1]; n+1];
        dp[0][0] = 1;
        for r in 1..=n {
            for mass in 1..=n {
                for len in 1..=cap.min(mass) {
                    let previous = dp[r-1][mass-len];
                    dp[r][mass] += previous;
                }
            }
        }
        dp.into_iter().map(|row| row[n]).collect()
    }
    let left = compositions(a,x);
    let right = compositions(b,y);
    let mut value = 0u128;
    for (r,&l) in left.iter().enumerate() {
        for (s,&q) in right.iter().enumerate() {
            let multiplicity = if r == s && r > 0 { 2 }
                else if r.abs_diff(s) == 1 { 1 } else { 0 };
            value += multiplicity * l * q;
        }
    }
    Ok(value)
}

#[cfg(test)]
mod binary_run_cap_tests {
    use super::*;

    #[test]
    fn bounded_run_compositions_match_2047_literal_words_and_1001_caps() {
        let mut words = 0;
        let mut controls = 0;
        for n in 0usize..=10 {
            let mut observations = Vec::new();
            for mask in 0..(1usize<<n) {
                let mut ones = 0;
                let mut peaks = [0usize;2];
                let mut last = 2usize;
                let mut length = 0;
                for i in 0..n {
                    let bit = (mask>>i)&1;
                    ones += bit;
                    length = if bit == last { length+1 } else { 1 };
                    last = bit;
                    peaks[bit] = peaks[bit].max(length);
                }
                observations.push((n-ones,peaks));
                words += 1;
            }
            for a in 0..=n {
                let b = n-a;
                for x in 0..=a {
                    for y in 0..=b {
                        let expected = observations.iter().filter(|(z,p)|
                            *z == a && p[0] <= x && p[1] <= y).count() as u128;
                        assert_eq!(binary_run_cap_count(a as u8,b as u8,x as u8,y as u8),
                            Ok(expected));
                        controls += 1;
                    }
                }
            }
        }
        assert_eq!((words,controls),(2047,1001));
    }

    #[test]
    fn balanced_sixty_symbol_population_has_dependent_run_caps() {
        let total = binary_run_cap_count(30,30,30,30).unwrap();
        let one = binary_run_cap_count(30,30,4,30).unwrap();
        let both = binary_run_cap_count(30,30,4,4).unwrap();
        assert_eq!(total,118264581564861424);
        assert_eq!(one,42994720561149221);
        assert_eq!(both,20056654770125212);
        assert!(both*total > one*one);
        assert_eq!(binary_run_cap_count(30,30,5,5),Ok(55410482289589690));
        assert_eq!(binary_run_cap_count(0,0,0,0),Ok(1));
        assert_eq!(binary_run_cap_count(0,4,0,3),Ok(0));
        assert_eq!(binary_run_cap_count(0,4,0,4),Ok(1));
        assert!(binary_run_cap_count(31,30,4,4).is_err());
        assert!(binary_run_cap_count(1,1,61,1).is_err());
    }
}


// Exact bounded rectangular partitions, represented only as nonincreasing
// integer row widths. No board, game state, or operational input.
struct DurfeeCounter {
    rows: usize,
    side: usize,
    memo: std::collections::BTreeMap<(usize, usize, usize), u64>,
}

impl DurfeeCounter {
    fn new(rows: usize, columns: usize, side: usize, area: usize) -> Result<Self, WordStudyError> {
        if rows > 16 || columns > 16 || side > rows.min(columns) || area > rows * columns {
            return Err(WordStudyError::Domain);
        }
        Ok(Self {
            rows,
            side,
            memo: std::collections::BTreeMap::new(),
        })
    }

    fn allowed(&self, remaining: usize, width: usize) -> bool {
        let index = self.rows - remaining + 1;
        (width >= index) == (index <= self.side)
    }

    fn mass(&mut self, remaining: usize, maximum: usize, area: usize) -> u64 {
        let key = (remaining, maximum, area);
        if let Some(&mass) = self.memo.get(&key) {
            return mass;
        }
        let mass = if remaining == 0 {
            u64::from(area == 0)
        } else {
            let mut total = 0;
            for width in 0..=maximum.min(area) {
                if self.allowed(remaining, width) {
                    total += self.mass(remaining - 1, width, area - width);
                }
            }
            total
        };
        // A rectangle through 16 by 16 has at most C(32,16) partitions.
        self.memo.insert(key, mass);
        mass
    }
}

/// Exact class size for fixed rectangle, largest square and area.
pub fn durfee_partition_count(
    rows: usize,
    columns: usize,
    side: usize,
    area: usize,
) -> Result<u64, WordStudyError> {
    Ok(DurfeeCounter::new(rows, columns, side, area)?.mass(rows, columns, area))
}

/// Lexicographic ordinal among nonincreasing row sequences, conditioned on
/// the specified area and largest square. Zero-padding of rows is explicit.
pub fn durfee_partition_rank(
    widths: &[u8],
    columns: usize,
    side: usize,
    mut area: usize,
) -> Result<Option<u64>, WordStudyError> {
    let rows = widths.len();
    let mut counter = DurfeeCounter::new(rows, columns, side, area)?;
    let mut maximum = columns;
    let mut rank = 0;
    for (i, &symbol) in widths.iter().enumerate() {
        let width = usize::from(symbol);
        let remaining = rows - i;
        if width > maximum || width > area || !counter.allowed(remaining, width) {
            return Ok(None);
        }
        for smaller in 0..width {
            if counter.allowed(remaining, smaller) {
                rank += counter.mass(remaining - 1, smaller, area - smaller);
            }
        }
        area -= width;
        maximum = width;
    }
    Ok((area == 0).then_some(rank))
}

/// Invert a conditioned ordinal using exact completion block masses.
pub fn durfee_partition_unrank(
    rows: usize,
    columns: usize,
    side: usize,
    mut area: usize,
    mut rank: u64,
) -> Result<Option<Vec<u8>>, WordStudyError> {
    let mut counter = DurfeeCounter::new(rows, columns, side, area)?;
    if rank >= counter.mass(rows, columns, area) {
        return Ok(None);
    }
    let mut maximum = columns;
    let mut widths = Vec::with_capacity(rows);
    for remaining in (1..=rows).rev() {
        let mut chosen = None;
        for width in 0..=maximum.min(area) {
            if !counter.allowed(remaining, width) {
                continue;
            }
            let mass = counter.mass(remaining - 1, width, area - width);
            if rank < mass {
                chosen = Some(width);
                break;
            }
            rank -= mass;
        }
        let Some(width) = chosen else {
            return Ok(None);
        };
        widths.push(width as u8);
        maximum = width;
        area -= width;
    }
    Ok((area == 0 && rank == 0).then_some(widths))
}

#[cfg(test)]
mod durfee_partition_ordinal_tests {
    use super::*;
    use std::collections::BTreeMap;

    fn literal(
        rows: usize,
        maximum: u8,
        next: &mut Vec<u8>,
        groups: &mut BTreeMap<(usize, usize), Vec<Vec<u8>>>,
    ) {
        if next.len() == rows {
            let side = next.iter().enumerate().filter(|(i, x)| usize::from(**x) > *i).count();
            let area = next.iter().map(|&x| usize::from(x)).sum();
            groups.entry((side, area)).or_default().push(next.clone());
            return;
        }
        for width in 0..=maximum {
            next.push(width);
            literal(rows, width, next, groups);
            next.pop();
        }
    }

    #[test]
    fn exact_durfee_ordinals_match_3431_literal_partitions() {
        let (mut words, mut classes) = (0, 0);
        for rows in 0..=6 {
            for columns in 0..=6 {
                let mut groups = BTreeMap::new();
                literal(rows, columns as u8, &mut Vec::new(), &mut groups);
                for ((side, area), group) in groups {
                    assert_eq!(
                        durfee_partition_count(rows, columns, side, area),
                        Ok(group.len() as u64)
                    );
                    for (rank, widths) in group.iter().enumerate() {
                        assert_eq!(
                            durfee_partition_rank(widths, columns, side, area),
                            Ok(Some(rank as u64))
                        );
                        assert_eq!(
                            durfee_partition_unrank(rows, columns, side, area, rank as u64),
                            Ok(Some(widths.clone()))
                        );
                        words += 1;
                    }
                    assert_eq!(
                        durfee_partition_unrank(rows, columns, side, area, group.len() as u64),
                        Ok(None)
                    );
                    classes += 1;
                }
            }
        }
        assert_eq!((words, classes), (3431, 756));
        let mass = durfee_partition_count(16, 16, 8, 128).unwrap();
        assert_eq!(mass, 4_836_452);
        for rank in [0, 1, mass / 2, mass - 2, mass - 1] {
            let word = durfee_partition_unrank(16, 16, 8, 128, rank).unwrap().unwrap();
            assert_eq!(durfee_partition_rank(&word, 16, 8, 128), Ok(Some(rank)));
        }
        assert_eq!(durfee_partition_rank(&[1, 2], 2, 1, 3), Ok(None));
        assert_eq!(durfee_partition_rank(&[2, 1], 2, 2, 3), Ok(None));
        assert_eq!(durfee_partition_count(0, 3, 0, 0), Ok(1));
        assert!(durfee_partition_count(17, 1, 1, 1).is_err());
    }
}

/// Exact zero-equal-neighbor class for a bounded, fixed multiset of
/// artificial symbols. No game state or actual strategy is involved.
struct SeparatedWordCounts {
    memo: std::collections::BTreeMap<(Vec<u8>, u8), u64>,
}

impl SeparatedWordCounts {
    fn new(counts: &[u8]) -> Result<Self, WordStudyError> {
        if !(2..=4).contains(&counts.len()) || counts.iter().map(|&x| u32::from(x)).sum::<u32>() > 24 {
            return Err(WordStudyError::Domain);
        }
        Ok(Self { memo: std::collections::BTreeMap::new() })
    }

    fn mass(&mut self, counts: &mut [u8], last: u8) -> u64 {
        let key = (counts.to_vec(), last);
        if let Some(&n) = self.memo.get(&key) { return n; }
        let value = if counts.iter().all(|&c| c == 0) { 1 } else {
            let mut n = 0;
            for i in 0..counts.len() {
                if i as u8 == last || counts[i] == 0 { continue; }
                counts[i] -= 1;
                n += self.mass(counts, i as u8);
                counts[i] += 1;
            }
            n
        };
        self.memo.insert(key,value);
        value
    }
}

pub fn separated_multiset_count(counts: &[u8]) -> Result<u64, WordStudyError> {
    Ok(SeparatedWordCounts::new(counts)?.mass(&mut counts.to_vec(), u8::MAX))
}

pub fn separated_multiset_unrank(counts: &[u8], mut ordinal: u64) -> Result<Option<Vec<u8>>,WordStudyError> {
    let mut counter = SeparatedWordCounts::new(counts)?;
    let mut left = counts.to_vec();
    let mut last = u8::MAX;
    let mut word = Vec::new();
    if ordinal >= counter.mass(&mut left,last) { return Ok(None); }
    while left.iter().any(|&x| x != 0) {
        let mut chosen = None;
        for i in 0..left.len() {
            if i as u8 == last || left[i] == 0 { continue; }
            left[i] -= 1;
            let n = counter.mass(&mut left,i as u8);
            if ordinal < n {
                chosen = Some(i as u8);
                break;
            }
            ordinal -= n;
            left[i] += 1;
        }
        let Some(symbol) = chosen else { return Ok(None); };
        word.push(symbol);
        last = symbol;
    }
    Ok(Some(word))
}

pub fn separated_multiset_rank(counts: &[u8], word: &[u8]) -> Result<Option<u64>, WordStudyError> {
    let mut counter = SeparatedWordCounts::new(counts)?;
    if word.len() != counts.iter().map(|&x| usize::from(x)).sum::<usize>() { return Ok(None); }
    let mut left = counts.to_vec();
    let mut last = u8::MAX;
    let mut rank = 0;
    for &symbol in word {
        let s = usize::from(symbol);
        if s >= left.len() || left[s] == 0 || symbol == last { return Ok(None); }
        for i in 0..s {
            if i as u8 == last || left[i] == 0 { continue; }
            left[i] -= 1;
            rank += counter.mass(&mut left,i as u8);
            left[i] += 1;
        }
        left[s] -= 1;
        last = symbol;
    }
    Ok(Some(rank))
}

#[cfg(test)]
mod separated_multiset_tests {
    use super::*;
    fn literal(left: &mut [u8], word: &mut Vec<u8>, out: &mut Vec<Vec<u8>>) {
        if left.iter().all(|&x| x == 0) {
            if word.windows(2).all(|w| w[0] != w[1]) { out.push(word.clone()); }
            return;
        }
        for i in 0..left.len() {
            if left[i] == 0 { continue; }
            left[i] -= 1;
            word.push(i as u8);
            literal(left,word,out);
            word.pop();
            left[i] += 1;
        }
    }

    #[test]
    fn separated_ordinals_match_358_literal_multiset_words() {
        let (mut words, mut populations) = (0,0);
        for a in 0..=3 { for b in 0..=3 { for c in 0..=3 {
            if a+b+c > 7 { continue; }
            let counts = [a,b,c];
            let mut remaining = counts;
            let mut out = Vec::new();
            literal(&mut remaining,&mut Vec::new(),&mut out);
            assert_eq!(separated_multiset_count(&counts),Ok(out.len() as u64));
            for (rank,word) in out.iter().enumerate() {
                assert_eq!(separated_multiset_rank(&counts,word),Ok(Some(rank as u64)));
                assert_eq!(separated_multiset_unrank(&counts,rank as u64),Ok(Some(word.clone())));
            }
            assert_eq!(separated_multiset_unrank(&counts,out.len() as u64),Ok(None));
            words += out.len();
            populations += 1;
        }}}
        assert_eq!((words,populations),(358,60));
        for (counts,mass) in [([8,8,8],2_403_588),([12,6,6],7_392),([10,10,4],74_448)] {
            assert_eq!(separated_multiset_count(&counts),Ok(mass));
            for ordinal in [0,1,mass/2,mass-1] {
                let word = separated_multiset_unrank(&counts,ordinal).unwrap().unwrap();
                assert!(word.windows(2).all(|w| w[0]!=w[1]));
                assert_eq!(separated_multiset_rank(&counts,&word),Ok(Some(ordinal)));
            }
        }
        assert_eq!(separated_multiset_count(&[13,6,5]),Ok(0));
        assert_eq!(separated_multiset_rank(&[2,1],&[0,0,1]),Ok(None));
        assert_eq!(separated_multiset_rank(&[1,1],&[0,2]),Ok(None));
        assert!(separated_multiset_count(&[25,0]).is_err());
    }
}
