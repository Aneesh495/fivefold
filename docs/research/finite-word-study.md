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


## Standalone offline interface and source package

The standalone Rust entry point uses only the standard library and the exact
study module. Build it from the checkout or the extracted source package:

```sh
rustc --edition=2021 research/finite-word-study/main.rs -o word-study
./word-study count 2 11 6 1
./word-study unrank 2 11 6 1 2 3
./word-study certify 2 11 6 1 > witness.txt
./word-study verify < witness.txt
```

The count is a space-separated exact polynomial. The pattern argument is a
comma-separated list of digit words or a single `-` for no rules. The empty
word is also represented by `-`. The rank and unrank operations print
`none` when the requested word or ordinal is outside the selected class.

The certificate is a canonical text format: its fixed header, declared
dimensions, pattern and prefix rows, transition rows and coefficient stages
are all preserved. Verification checks the byte and dimension bounds,
canonical representation and complete independent native recurrence. It
returns the verified polynomial or exits with error, never a partial claim.

```sh
python3 research/finite-word-study/package.py finite-word-study.tar.gz
python3 research/finite-word-study/acceptance.py
```

The archive has explicit source files, fixed ownership and timestamps, and
deterministic order; two fresh builds must have identical bytes with the same
compressor. Acceptance reconstructs the archive in a clean directory,
compiles and tests both source and relocated Rust, and independently compares
60 population certificates and 360 ordinal cases per environment. A 60-symbol binary no-adjacent-ones
certificate is compared against exact binomial coefficients, and a 105-bit
free-family rank class exercises extreme ordinals. It
rejects altered counts, malformed dimensions, noncanonical trailing data and
out-of-domain requests. This is source package evidence, not a claim of a
public release or validation of the existing game engine.
