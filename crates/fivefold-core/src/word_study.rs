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
}
