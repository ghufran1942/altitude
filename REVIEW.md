# Review rules

The reviewer reads this file from the default branch, never from the chain under review.
It reviews a chain one commit at a time. Each rule has a trigger that can be seen in a
diff, a check, and where the rule came from.
Add a rule when the same problem shows up in two chains. Delete rules that never fire.

## Always

| Trigger | Check | Origin |
| --- | --- | --- |
| Any commit | Subject is `[<ID>] <step>` and the diff stays inside that step's Files | Kit default |
| Any commit | It does one thing and passes on its own: reverting it removes exactly that step | Kit default |
| New or changed behaviour | A test asserts the requirement's acceptance check | Kit default |
| Test file changed | No test was skipped, deleted, loosened, or given a sleep or retry to pass | Kit default |
| `REVIEW.md`, `.devteam/`, `.github/workflows/` changed in a chain | Flag it: only the integrator or a human changes these | Kit default |
| The chain as a whole | The commits deliver the chain's Scope, in plan order | Kit default |
| A formula, constant or required behaviour from a reference | It matches the digest item cited in the step's Refs | Kit default |
| A test asserts only that something fails or succeeds, uses a tolerance wider than the requirement, or passes with the implementation removed | Flag it as `test-strength` | Kit default |
| Code covered by a `standards.md` rule | The rule holds | Kit default |
| A guard, branch, check, config key or error handler is deleted | The commit message states why it existed (blame, ADR, digest item) and why that reason no longer holds | Kit default: Chesterton's Fence |
| The output, order, error text, default or timing of a public interface changes | A requirement in the step's Reqs names the change | Kit default: Hyrum's Law |
| A new interface, base class, generic helper or factory | It has two or more callers, or a requirement asks for it | Kit default: Rule of Three |
| A change made for performance | The commit message carries a before/after measurement | Kit default: measure before optimizing |
| Metaprogramming, reflection, or a dense one-line expression | Plain code cannot do the same | Kit default: Kernighan's Law |

## Project rules

| Trigger | Check | Origin |
| --- | --- | --- |
| TODO: e.g. a serialized type changes | Old data still loads | chain name, incident |
