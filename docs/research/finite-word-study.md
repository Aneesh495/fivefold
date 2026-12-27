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

## Exact conditioned ordinal indexing

A completion table indexes remaining length, prefix state and remaining
distinguished-symbol count. At each prefix, the total mass of all smaller
allowed symbol branches is the exact rank increment; unranking subtracts
those whole branch masses until the unique branch containing the requested
rank is found. This makes rank/unrank inverse without enumerating the
potentially enormous accepted family. Out-of-range ordinals and rejected
words return no value; invalid bounds return a domain error.

The permanent tests literally enumerate and sort four binary/ternary word
families through length six, compare every conditioned ordinal and reject
the first nonexistent rank. A length-60 free family tests rank zero, one,
middle and final ordinals using counts larger than u64, with exact inverse.

## Detached finite coefficient witness

A witness records the declared canonical pattern set, exact state prefixes,
transition table, every count stage, and the distinguished symbol. Separate
verification enumerates candidate suffixes by their literal offset, checks
all missing and present edges, then reconstructs every coefficient from
incoming edges to that state. It checks canonical ordering and exact table
shapes before replay. Induction from the unit empty-word mass proves that
all prior checked coefficients are bounded by the total possible words,
even when a submitted coefficient is maliciously large.

The independent tests exhaust four small pattern families over three
symbols, including the empty rule family, a single-symbol rule and
duplicate rules. Every intermediate state/coefficient stage is also
checked directly by literal accepted prefixes. They also reject altered state sets, transition edges,
pattern order, initial/intermediate/final mass and malformed row counts.
