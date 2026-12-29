# Milestone 12: licence, documents, submission

29 December 2026. Goal: everything a stranger needs to understand the project, run it, check it and use it, with nothing in it that is not true.

## 1. Verdict: PASS

## 2. What is there

| Planned | Where | Status |
|---|---|---|
| Root licence | [LICENSE](../LICENSE), Apache-2.0 | PASS |
| Work of others, Nethermind and RISC Zero among them | [THIRD_PARTY.md](../THIRD_PARTY.md), with the licence of every library group | PASS |
| Architecture | [architecture.md](../docs/architecture.md) | PASS |
| Threat model and limits of the security | [security.md](../docs/security.md) | PASS |
| Trust model | [trust-model.md](../docs/trust-model.md) | PASS |
| Contract and its functions | [price-consumer.md](../docs/price-consumer.md) | PASS |
| Installation | [README](../README.md#how-to-run), and `scripts/setup-linux.sh` for proving | PASS |
| Repeating the whole way | [end-to-end.md](../docs/end-to-end.md) | PASS |
| Running the tests | [README](../README.md#run-the-checks) | PASS |
| Checking a proof | [README](../README.md#how-to-run), [proving.md](../docs/proving.md) | PASS |
| Speed | [Milestone 10](milestone-10.md) | PASS |
| Demo | `scripts/demo.sh`, one command | PASS |
| Text for the submission | [submission.md](../docs/submission.md) | PASS |
| Picture | [demo.svg](../docs/demo.svg), drawn from the output of a real run | PASS |

## 3. How the texts were checked

A second review, separate from the writing, compared every claim in seven documents with the code. It was done inside the project, so it is not an outside review. 19 sentences and 12 smaller points were wrong, too strong or outdated, and all are corrected. The most serious:

| Said | True |
|---|---|
| Invented ledgers give no proof | They can, with invented validators. The contract refuses those |
| The project joins three things from 2026 | One is from 2026. SEP-40 and Stellar's exchange are older |
| A tiny trade cannot set both averages | It can if it is the only one. The limit on volume stops that |
| Every field of a proof file is checked | Three are the prover's own notes |

The review also found that something was missing from the demo: it never showed a quiet market being refused, which is what the project is for. Now it does.

Every link in every document was opened by a script: 51 addresses on the web answered, and all 123 links to files in this repository lead somewhere.

## 4. Commits

| Commit | What |
|---|---|
| `baea631` | add the Apache-2.0 licence |
| `11e5d75` | name the work of others and its licences |
| `bfd6cae` | name the price contract on testnet and what it costs |
| `260ad47` | correct what a second reader found |
| `d652daf` | the price contract is on testnet, and there are two proofs of prices |
| `209f7f8` | README, architecture and submission text for the final version |

## 5. Tests

No code changed after the second freeze of [Milestone 11](milestone-11.md#2-the-freeze):

```
$ git diff --name-only aa52e3d..HEAD | grep -vE '\.(md|svg|png)$'
(nothing)
```

## 6. The repository is public

It has been public since 29 December 2026. Afterwards, without a login: the page opened, the links of the README worked, and a new copy checked the proof of Milestone 8 with the README's command: `VALID`.

## 7. Limitations

- No video. The rules call it optional.
- Nobody outside the project has read the documents.

## 8. Against the hackathon's four criteria

- **Working product.** One command shows it, and one more checks the proof.
- **Innovation.** `submission.md` says what is new and what is not.
- **Market fit.** The README says who it is for, and that no lending contract has used it yet.
- **Code quality.** What is unfinished is named where somebody would look for it.
