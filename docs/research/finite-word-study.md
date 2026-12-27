# Standalone finite forbidden-word automata

This exact finite combinatorics study operates only on synthetic integer
symbols, not a board position or game strategy. The alphabet has size two
through four. A finite set of nonempty forbidden words has at most sixteen
members of length at most eight. The empty pattern family permits all words.

Construct the deterministic prefix automaton whose states are all distinct
proper pattern prefixes (including the empty prefix). On extension by an
integer symbol, reject exactly when a forbidden suffix completes; otherwise
retain the longest suffix that is a known proper prefix. Prefix ordering is
canonical; redundant or repeated input patterns do not multiply states.

For bounded word length at most sixty, propagate an exact integer polynomial
per state. Coefficient k counts accepted words with exactly k occurrences of
one designated symbol. This is a finite counting problem, not a probability
model. At most 4^60 words are possible, so u128 arithmetic remains exact.
The empty word contributes one. Limits that exceed this contract are rejected.

Tests literally enumerate every binary two-symbol forbidden-pair family
through length eight, then a mixed-length ternary family through length
seven. A no-pattern 60-symbol control checks 4^60 and 3^60 exactly; the
binary repeated-symbol control checks the independent Fibonacci recurrence.

Further scoped milestones: conditional rank/unrank; detached transition and
count witnesses; isolated offline interface and reproducible acceptance.
