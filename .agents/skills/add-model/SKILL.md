---
name: add-model
description: Add a model to the stopdividingbyfour registry, or change how one is counted. Use when a new model is released, a model ID is unknown or unsupported, checking whether a model shares a known tokenizer, or measuring provider overhead for OpenAI and Anthropic models.
---

Run commands from the repository root. The [model catalog guide](../../../crates/stopdividingbyfour-registry/families/README.md) defines every field in `families/`. Read it before editing a family file.

- **Check what exists**
  - Run `mise exec -- cargo run --locked --release -p stopdividingbyfour-train -- resolve <model-id>`. IDs are case-sensitive, and a prefix may already cover the model.
  - Search `crates/stopdividingbyfour-registry/families/` for the model and its siblings. A resolved model may still have no way to be counted.
- **Choose how it is counted.** Take the first that applies.

  | What is available | What to do |
  |---|---|
  | A public tokenizer file | Follow [Adding a model](../../../crates/stopdividingbyfour-registry/families/README.md#adding-a-model). The Hub adapter discovers public repositories on demand. Only pin one for offline lookup or training. |
  | Provider documentation naming a known tokenizer | Add a `[[source]]` with `kind = "provider"` with that `reference` to the tokenizer's family file. |
  | Only an OpenAI or Anthropic counting endpoint | Match it against the local tokenizers, then measure its overhead, as below. |
  | None of these | Add a `[[source]]` with `kind = "provider"` under `families/unknown/` with a `note` saying why. It is then known but unsupported. |

- **Match against the local tokenizers**
  - Use [compare-provider-counts](../compare-provider-counts/SKILL.md) to compare several models, check drift by domain, or verify a match on the full test split.
  - This sends public corpus samples to the provider, subtracts the overhead, and ranks every tokenizer in `data/labels` by how many counts agree.

    ```sh
    mise exec -- python crates/stopdividingbyfour-train/scripts/match_tokenizer.py openai <model-id>
    ```
  - Treat anything short of a full match as a different tokenizer. Unrelated tokenizers still agree on many short texts.
  - Report a full match with the sample count and get the maintainer's approval before mapping the model. For count evidence alone, use `kind = "count_match"` with explicit tested IDs in a family that allows `matching_raw_counts` reuse. Record the measurement above the `[[source]]`. This enables estimates only.
  - A model can be mapped in only one file. Move its `[[count_api]]` entry and `single_message_overhead` along with its `[[source]]`.
- **Measure `single_message_overhead`**
  - Add the `[[source]]` and `[[count_api]]` tables without it. Then run this, which fills in every model that has none.

    ```sh
    mise exec -- python crates/stopdividingbyfour-train/scripts/calibrate_overhead.py --write
    ```
  - Never copy it from a sibling model or type it by hand. If the probes disagree, leave it out: message requests still work, and text-only requests return an error.
  - Update the expected values in `resolved_text_of_bundled_models` in `crates/stopdividingbyfour-registry/src/models.rs` if it covers the model.
- **Handle keys**
  - The scripts read `OPENAI_API_KEY` and `ANTHROPIC_API_KEY` from the environment. Inject them for the one command from your secret manager. Never print them or write them to a file.
  - Send only the scripts' fixed probes and the checked-in corpus to a provider.
- **Verify**
  - Run `mise exec -- pnpm nx run @stopdividingbyfour/registry-worker:snapshot` and review the [generated files](../../../apps/registry/README.md#publish-a-revision). A new alias typically changes only the family file and snapshot. A new bundled estimator also generates Cargo features and the facade README row.
  - Run `mise exec -- pnpm nx run stopdividingbyfour-registry:test`. It rejects unknown fields, duplicate models, and `count_api` models the file does not map.
  - For an endpoint-only model, start the [server](../../../apps/server/README.md) with `COUNT_API_FALLBACK=true` and a key, then send `/count` one `text` request and one `messages` request.
  - Finish with the [contributing checklist](../contributing/SKILL.md). In the PR, list the model IDs, the references, and any measured numbers with their sample counts.
