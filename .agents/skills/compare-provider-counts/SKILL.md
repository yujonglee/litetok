---
name: compare-provider-counts
description: Compare OpenAI and Anthropic counting APIs against local tokenizer labels or sibling models. Use to investigate unpublished tokenizers, model drift, and whether an estimator can be reused.
---

Run from the repository root. Check each case-sensitive model ID with the [add-model skill](../add-model/SKILL.md) and check the provider's current tokenizer documentation first. Include a known model as a baseline when testing a new generation.

## Collect comparable counts

Inject `OPENAI_API_KEY` or `ANTHROPIC_API_KEY` for the command from a secret manager. Never print or persist credentials. The matcher sends fixed probes and public test texts as individual user messages. Use a fresh output directory so a failed run cannot leave an earlier result in the comparison.

```sh
results=$(mktemp -d)
matcher=crates/stopdividingbyfour-train/scripts/match_tokenizer.py
mise exec -- python "$matcher" openai gpt-6-astra --stratified --csv "$results/astra.csv"
mise exec -- python "$matcher" anthropic claude-opus-4-6 --stratified --csv "$results/opus.csv"
mise exec -- python "$matcher" anthropic claude-sonnet-5-5 --stratified --csv "$results/sonnet.csv"
```

- Each run measures single-message overhead using four pairs of single and doubled probes. If the probes disagree, stop comparing that ID. Record HTTP 400/404 as unavailable for this request. For persistent 429s, respect Retry-After and run one model at a time.
- `--stratified` selects the 15th, 45th, 72nd and 95th percentiles by UTF-8 byte length within each domain. The current split gives 112 texts across 28 domains plus eight calibration requests per ID. Use `--all` in place of `--stratified` on representative matches to confirm across the entire test split.
- The report ranks local tokenizer labels by exact count agreement. CSV `text_tokens` already excludes overhead. `local_tokens` comes from the highest-ranked tokenizer for that run. Check for ties and mismatches even when totals agree.

## Compare generations

Run the following on two CSVs from the same selection. The first is the baseline. Compare absolute error and changes in total tokens by domain, especially across languages, code and prompts.

```sh
mise exec -- python - "$results/opus.csv" "$results/sonnet.csv" <<'PY'
import csv
import sys
from collections import defaultdict

def read(path):
    with open(path, newline="", encoding="utf-8") as source:
        return {
            (row["domain"], row["index"], row["text_sha256"]): int(row["text_tokens"])
            for row in csv.DictReader(source)
        }

baseline, candidate = map(read, sys.argv[1:])
if not baseline or baseline.keys() != candidate.keys():
    raise SystemExit("Expected identical nonempty samples")
groups = defaultdict(list)
for key, count in baseline.items():
    pair = count, candidate[key]
    groups[key[0]].append(pair)
    groups["overall"].append(pair)
for domain, pairs in sorted(groups.items()):
    total = sum(a for a, b in pairs)
    delta = sum(b - a for a, b in pairs)
    change = f"{delta / total:+.2%}" if total else "n/a"
    mae = sum(abs(b - a) for a, b in pairs) / len(pairs)
    matches = sum(a == b for a, b in pairs)
    print(domain, f"{matches}/{len(pairs)} equal, MAE {mae:.2f} tokens, total change {change}")
PY
```

## Decide what the evidence supports

- Report date, endpoint, request shape, model IDs, overhead, sample counts, agreement and failures. Link the [OpenAI](https://developers.openai.com/api/docs/guides/token-counting) or [Anthropic](https://platform.claude.com/docs/en/build-with-claude/token-counting) counting documentation.
- For a full local match, propose an estimate-only `count_match` source for the tested IDs. Count equality cannot verify segmentation, token IDs, multi-message framing or tools. Follow [add-model](../add-model/SKILL.md) for approval, calibration and tests.
- For any mismatch, retain the unknown tokenizer classification unless independent evidence identifies it. When comparing siblings, compare their disagreement with the estimator's held-out error in the same units and request shape. A small difference can support sharing an estimator within a provider group. Document systematic language or domain differences separately.
