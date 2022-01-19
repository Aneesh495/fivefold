use serde::{Deserialize, Serialize};

use fivefold_core::Coord;

/// Bound classification stored inside each two-tier transposition entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TtBoundKind {
    Exact,
    LowerBound,
    UpperBound,
}

/// Fixed-size transposition entry storing score, best move, search depth, age, and bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TtSlotEntry {
    pub key_hi: u64,
    pub key_lo: u64,
    pub best_move: Option<Coord>,
    pub score_cp: i32,
    pub depth: u8,
    pub bound: TtBoundKind,
    pub age: u16,
}

#[derive(Debug, Clone, Copy, Default)]
struct TwoTierBucket {
    deep: Option<TtSlotEntry>,
    always: Option<TtSlotEntry>,
}

/// Telemetry summarizing transposition table utilization and lookup effectiveness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TtTelemetry {
    pub bucket_count: usize,
    pub occupied_slots: usize,
    pub probes: u64,
    pub hits: u64,
    pub overwrites: u64,
    pub generation_age: u16,
}

/// Two-tier fixed-capacity replacement-scheme Transposition Table (`deep-slot` + `always-replace`
/// slot per hash bucket) with ply-adjusted mate score normalization.
pub struct TwoTierTranspositionTable {
    buckets: Vec<TwoTierBucket>,
    mask: usize,
    generation_age: u16,
    probes: u64,
    hits: u64,
    overwrites: u64,
}

impl TwoTierTranspositionTable {
    /// Allocates a table rounded to a power of two (minimum 64 buckets).
    pub fn with_bucket_pow2(pow2: u32) -> Self {
        let count = (1usize << pow2.clamp(6, 20)).max(64);
        Self {
            buckets: vec![TwoTierBucket::default(); count],
            mask: count - 1,
            generation_age: 1,
            probes: 0,
            hits: 0,
            overwrites: 0,
        }
    }

    #[inline]
    pub fn advance_generation(&mut self) {
        self.generation_age = self.generation_age.wrapping_add(1).max(1);
    }

    #[inline]
    pub fn clear(&mut self) {
        for b in &mut self.buckets {
            *b = TwoTierBucket::default();
        }
        self.probes = 0;
        self.hits = 0;
        self.overwrites = 0;
    }

    /// Probes for `(key_hi, key_lo)`, adjusting any stored mate score back to `ply`.
    pub fn probe(&mut self, key_hi: u64, key_lo: u64, ply: usize) -> Option<TtSlotEntry> {
        self.probes += 1;
        let idx = (key_lo as usize) & self.mask;
        let b = &self.buckets[idx];
        for cand in [b.deep, b.always].into_iter().flatten() {
            if cand.key_hi == key_hi && cand.key_lo == key_lo {
                self.hits += 1;
                let mut adjusted = cand;
                adjusted.score_cp = decode_mate_score(cand.score_cp, ply);
                return Some(adjusted);
            }
        }
        None
    }

    /// Inserts or replaces an entry using two-tier policy: preserve the highest-depth entry from
    /// the active generation in `deep`, and keep recent frontier lookups in `always`.
    pub fn store(&mut self, mut entry: TtSlotEntry, ply: usize) {
        entry.score_cp = encode_mate_score(entry.score_cp, ply);
        entry.age = self.generation_age;
        let idx = (entry.key_lo as usize) & self.mask;
        let bucket = &mut self.buckets[idx];

        let replace_deep = match bucket.deep {
            None => true,
            Some(cur) => {
                (cur.key_hi == entry.key_hi && cur.key_lo == entry.key_lo && entry.depth >= cur.depth)
                    || cur.age != self.generation_age
                    || entry.depth >= cur.depth
            }
        };

        if replace_deep {
            if let Some(prev_deep) = bucket.deep {
                if !(prev_deep.key_hi == entry.key_hi && prev_deep.key_lo == entry.key_lo) {
                    bucket.always = Some(prev_deep);
                    self.overwrites += 1;
                }
            }
            bucket.deep = Some(entry);
        } else {
            if bucket.always.is_some() {
                self.overwrites += 1;
            }
            bucket.always = Some(entry);
        }
    }

    pub fn telemetry(&self) -> TtTelemetry {
        let mut occupied = 0usize;
        for b in &self.buckets {
            if b.deep.is_some() {
                occupied += 1;
            }
            if b.always.is_some() {
                occupied += 1;
            }
        }
        TtTelemetry {
            bucket_count: self.buckets.len(),
            occupied_slots: occupied,
            probes: self.probes,
            hits: self.hits,
            overwrites: self.overwrites,
            generation_age: self.generation_age,
        }
    }
}

#[inline]
fn encode_mate_score(score: i32, ply: usize) -> i32 {
    if score >= 90_000 {
        score.saturating_add(ply as i32)
    } else if score <= -90_000 {
        score.saturating_sub(ply as i32)
    } else {
        score
    }
}

#[inline]
fn decode_mate_score(score: i32, ply: usize) -> i32 {
    if score >= 90_000 {
        score.saturating_sub(ply as i32)
    } else if score <= -90_000 {
        score.saturating_add(ply as i32)
    } else {
        score
    }
}
