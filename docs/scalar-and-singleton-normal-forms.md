# Immediate scalar parameters and one-object receipts

A pure scalar capture immediately preceding its only consumer can share that
consumer's parameter evaluation point. Comparison inlines it for one Draw,
GainLife, LoseLife, Mill, Scry or Surveil recipient, or a common LoseLife or Mill
amount for the ability controller's opponents. The proof also covers
DealDamage's common amount, one object counter placement, one Snapshot pump's
stats, and the two stats of one defined token. The capture has one
definition, and every typed use must be one of the audited next parameters.
Intervening effects, later uses and captures in future programs prevent the
reduction. Enclosing abilities with independent descendant Ability scopes keep
the existing conservative capture policy.

The parameters are evaluated before the consuming operation changes game state.
The token subset creates exactly one token for one player from the creating
effect's definition, with no chosen attributes, abilities, copied abilities or
additional entry state. Its stat expressions use the creating scope and are
evaluated before creation. Several tokens or players, rules-defined recipes,
copy recipes and entry choices retain their captures. Live continuous effects
remain separate from Snapshot pumps.

The shared bounded pure-read proof admits deterministic arithmetic and current
object/player queries, announced X, the matched event amount and party size.
It also admits recorded payment inputs, object transitions, a matched event
group or block pair, recorded die results, simple event counts and totals, and
snapshots tied to the turn boundary or the casting of this spell. These reads
observe the same state before the atomic operation or Snapshot effect.
Captured characteristic views and primitives retain their original form.
Signed substitution checks overflow and preserves
dynamic count validation rather than introducing a negative literal count.
Cloned target/binding leaves retain their original sites; removed capture sites
are accounted for by mapped canonicalization. Ordinary authored print operands
retain the immediate capture.

A second proof concerns a directly preceding ChooseObjects operation whose
native singular-operation contract establishes a maximum of one chosen object.
The next Move, Reveal, Destroy, DiscardObjects or SetTapped selector can express
`One(Result(choice, After, 0))` as `Selected(choice)`. Empty choices select nothing
in both forms. The result ID and its origin move intact, with no zone query or
incarnation change. Before, nonzero indices, plural/dynamic choices, nonadjacent
definitions and gathered loop results provide no such proof. A local choice and
consumer within one loop iteration retain that local result context. Exported
gathered sets retain their cardinality.

An immediately preceding `ExileLibraryUntil` that stops after one match also
proves a singleton receipt for `PlayCards.cards`. The cast can be the next
instruction or the first action in its conditional or optional continuation.
`One(Query(ExileUntilMatches(result), 0))` then compares as the whole matching
receipt, including beneath a cast's filter. The scalar query remains available
for other operands, and casts from plural or gathered receipts retain explicit
indices.

These proofs require lossless native operands. Captures also require the
complete typed result-use context. Printing uses the same operation and
cardinality proofs to reconstruct one-object references and immediate captures
from their current operands. Synthesized captures use fresh IDs outside every
original typed result ID, including nested scopes and unresolved references.
Each view introduces at most 64 captures and must normalize to the input
before the printer uses it. Every printed candidate still requires a verified
reparse, independently of exact wording or reference agreement.
