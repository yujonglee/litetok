# Registry specification · request profiles and media rules

This specification defines `provider-events-v3` and `media-v3` for `/v1/latest.json` with
`schema_major = 1`. The [registry guide](README.md) covers reader compatibility and publishing.

A model chooses its text tokenizer once. Each request shape can select a different rendering profile.
The profile owns every numeric charge for that rendering. The SDK owns parsing, grouping, arithmetic,
rounding and eligibility. Hosted counting is a separate capability with an explicit link to a probe.
Both the bundled tables and the downloadable snapshot compile from the same validated records.

## Validation cases from revision 13

- **One value has two owners.** Revision 13 repeats the first-user cost for all 15 hosted OpenAI IDs.
  All 15 agree. In a copy of the snapshot, changing only Astra's local cost from 6 to 70 passed
  validation and changed the Responses total for `Hello` from 7 to 71. A single reference eliminates
  that disagreement. [Current authoring](../../crates/stopdividingbyfour-registry/families/bpe/o200k_base.toml)
- **A download loses capabilities.** The publisher omits 24 Mistral and 9 Gemini endpoint declarations.
  Gemini transitions and video come from bundled tables. Of 223 explicit video IDs, 30 have no
  text, image or audio match for direct snapshot lookup. The runtime also drops the validated exact
  descriptor when it binds the model. [Publisher](../../crates/stopdividingbyfour-registry/src/snapshot/publish.rs)
  · [Binder](../../crates/stopdividingbyfour-runtime/src/snapshot.rs)
- **A fit can change meaning with identical weights.** Changing only the trained reply cost from 6 to 7
  passed the coefficient check and changed Sonnet 5.5's `Hello world` total from 12 to 11.
  Five image formula variants accepted reversed bounds in separate test snapshots.
  [Current validation](../../crates/stopdividingbyfour-registry/src/snapshot.rs)

## 1. Author a family once

Keep the family file, estimator policy, source pins and artifact locks. Give each source a local name.
Move model membership, API choice and profile selection into a group. The example shows one group
in the `o200k_base` family. Other groups can reuse its source or profile independently.

<!-- family -->
```toml
[sources.astra]
kind = "count_match"
reference = "https://developers.openai.com/api/docs/guides/token-counting"

[profiles.oai-compact]
kind = "openai"

[profiles.oai-compact.params]
first_user = 6
next_turn = 4
assistant_extra = 2
tool_prefix = 15
expanded_properties = false
bare_function = 6
expanded_function = 19
description = 2
first_field = 5
expanded_first_field = 2
next_field = 3

[[group]]
models = ["gpt-6.3-astra", "gpt-6.3-astra-healthcare"]
source = "astra"
exact = "unsupported"
requests = { chat = "oai-compact", responses = "oai-compact" }
count_api = { provider = "openai", probe = "measured" }
evidence = { shape = "responses", date = "2026-12-23", pairs = 4 }
```

- A group owns either a nonempty `models` list or a nonempty `prefixes` list. Each selector has one
  owner across families after resolving imports. Preserve the existing lock verification for imported
  checkpoints. Explicit overrides of imports must identify their replaced source. Reject ambiguous owners.
- Require explicit choices. Use `requests = {}` for generic rendering and `count_api = "none"` for
  local-only groups. Prefix groups require both empty choices. The compiler omits empty choices on the wire.
  A count match proves raw token counts only. Its exact policy must be `unsupported`.
- Profile IDs are global. Define each complete profile once. Groups can share one by ID.
  To change a cost for one sibling, split the group and reference a new profile.
  Calibration writes locate the unique provider, model and shape, then check the affected IDs
  before editing a shared profile. Ambiguous writes fail. Reordering groups cannot change output.
- Keep probe evidence in authoring. A measured probe requires a date, native shape and positive
  pair count per covered ID. Verify the same nonnegative `2 × count(A) − count(AA)` on every pair.
  A borrowed probe requires `borrowed_from` naming a directly measured model with the same provider
  and native profile. The four Mythos IDs borrow from `claude-sonnet-5-5`.
  Evidence covers only that probe. Store results for additional shapes separately.

## 2. Compile one closed snapshot

Require these root fields. Readers reject unknown fields, duplicate object keys and positional arrays
where a named record is expected. Each collection is an array of objects.

| Field | Required meaning |
| --- | --- |
| `schema_major`, `version` | Integer 1 and a strictly positive u32 data revision |
| `request_rule`, `media_rule` | `provider-events-v3` and `media-v3` |
| `fits`, `tokenizers` | Revision 13 training and assignment variants with the fit digest below |
| `profiles` | Unique `{id, kind, params}` records with a closed parameter set per kind |
| `models` | Text and request rules keyed by exact ID or prefix |
| `images`, `audio`, `video` | Independent collections of `{id, formula, models, prefixes}` |
| `masks` | Exact exclusions, each with `id` and one `capability` |

The compiler emits one record per selector. This excerpt is the first model from the group above
and its referenced profile. Multiple shapes can share one definition.

<!-- projection -->
```json
{
  "models": [
    {
      "id": "gpt-6.3-astra",
      "tokenizer": "o200k_base",
      "reason": "matching_raw_counts",
      "exact": "unsupported",
      "requests": { "chat": "oai-compact", "responses": "oai-compact" },
      "count_api": { "provider": "openai", "probe": "measured" }
    }
  ],
  "profiles": [
    {
      "id": "oai-compact",
      "kind": "openai",
      "params": {
        "first_user": 6, "next_turn": 4, "assistant_extra": 2, "tool_prefix": 15,
        "expanded_properties": false, "bare_function": 6, "expanded_function": 19,
        "description": 2, "first_field": 5, "expanded_first_field": 2, "next_field": 3
      }
    }
  ]
}
```

Every model requires `id`, `tokenizer`, `reason` and `exact`. Retain revision 13's typed exact
descriptors and match reasons. Optional `prefix: true` selects a prefix. Optional `requests` and
`count_api` apply only to exact IDs. Remove model-level `framing`, `raw_frame` and `provider`.
A tokenizer with an unsupported assignment can still carry a request profile or a hosted API.

Sort records by ID in UTF-8 byte order, exact models before prefixes, masks by ID then capability,
and each media selector list by ID. Sort object keys recursively, preserve coefficient order, emit
compact UTF-8 JSON with one trailing LF and retain exact integer values including u64 media fields.
Set the revision before serialization. Replace the publisher's reliance on a fixed JSON header.

## 3. Bind profiles by request shape

Every parameter listed below is required. Costs are integers from 0 through 65,535.
Only `expanded_properties` is boolean. Use checked wide arithmetic before converting to SDK totals.
Model names, endpoint availability and tokenizer identity never select a profile implicitly.

- **`openai`** supports `chat` and `responses`. Use the parameters shown above. Charge `first_user`
  once, `next_turn` after the first message and `assistant_extra` per assistant message. Charge
  `tool_prefix` once for the list. A function with a properties object and `expanded_properties`
  uses `expanded_function` and `expanded_first_field`. Otherwise use `bare_function` and `first_field`.
  Charge `next_field` for later fields and `description` per nonempty description.
  Keep the SDK's eligibility checks. Nested schemas and schema-valued `additionalProperties`
  take the complete JSON path. [Function eligibility](../../crates/stopdividingbyfour-providers/src/request.rs)
- **`grok`** supports `chat` and `responses`. Charge `first_user` on the first role plus
  `first_assistant_extra` for an assistant start. For subsequent roles, test in order
  `repeat_tool`, `repeat`, `to_assistant`, `other_transition`. Charge `extra_call` for each
  additional consecutive call within a turn. Grok 4.7 uses 1251, 2, 4, 1, 5, 3 and 2 respectively.
  Both Grok 4.20 modes share a tokenizer and select different first-user costs of 184 and 186.
- **`mistral`** supports `chat` and `responses`. Charge `first_user` on the first user turn,
  `repeat_user` for adjacent users and `later_user` for other subsequent users. Use `system`
  for system or developer turns, `other_turn` for remaining roles and `tool_list` once per rendered list.
- **`gemini`** supports `generate_content`. Start with `first_user` or `first_model`, then charge
  `user_to_user`, `user_to_model`, `model_to_user` or `model_to_model`. Add `system` once when present.
  Carbon's user → model → user with system adds 34 + 1 + 9 + 5 = 49 tokens.
- **`messages`** supports `messages`. Use the existing `Framing` record with `per_message`, `per_name`,
  `reply`, `system` and `tools`. The latter requires `present`, `present_serial`, `choice_any`,
  `choice_tool`, `single_call`, `parallel_turn`, `parallel_call` and `per_input`. Preserve the separate
  raw and joint paths, including adjacent assistant tool-call grouping on the raw path.
  [Event accounting](../../crates/stopdividingbyfour-runtime/src/countable.rs)

Select the shape before rendering. A missing shape uses the SDK's generic uncalibrated path.
An incompatible declared profile fails validation. Raw-text input bypasses request charges.
A new model can reuse any compatible local profile without a hosted endpoint. New event types,
parsers or grouping behavior require SDK support and a new request contract.

### Hosted counting

`count_api.provider` chooses a host-supported endpoint. The host supplies destination and credentials.
`probe` is `measured`, `borrowed` or `none`. The first two require a compatible native profile.
A measured probe authorizes subtraction for raw-count comparisons. A borrowed baseline is an
estimate and cannot establish raw-fit equivalence. With `none`, only full request counts are available.

| Provider | Native shape | Profile kind | One nonempty user message at default settings |
| --- | --- | --- | --- |
| `openai` | `responses` | `openai` | `first_user` |
| `mistral` | `responses` | `mistral` | `first_user` |
| `anthropic` | `messages` | `messages` | `per_message + reply` |
| `gemini` | `generate_content` | `gemini` | `first_user` |

Reject a derived baseline above 65,535. A provider total below the baseline invalidates the probe.
An endpoint can exist without a local profile when `probe` is `none`.

## 4. Preserve training identity

Keep the `linear-v1` feature order, pair table, rounding and 23 finite binary32 weights.
Replace `coefficients_sha256` with `fit_sha256`. Hash the concatenation of these two byte strings
using SHA-256 and encode the result as lowercase hexadecimal.

1. RFC 8785 canonical UTF-8 JSON for `["fit-v1", id, contract, source_sha256, training]`, without a newline.
   Omit absent optional fields. Include the complete tagged training record and its original frame.
2. Exactly 92 bytes from the 23 unsigned coefficient bit patterns in feature order, little-endian.

The digest detects accidental edits. The build must also verify the source artifact and training pins.
The target profile and current model membership can change independently.

<details>
<summary>Digest test vector for the revision 13 Sonnet fit</summary>

<!-- fit -->
```json
{
  "id": "claude-4.7-5.x",
  "contract": "linear-v1",
  "source_sha256": "d0d2aed461e12c4b2fe78b77a0d1171c3f7f4a87b8918249dc5c63b49615b885",
  "training": {
    "single_user_request": {
      "model": "claude-sonnet-5-5",
      "trained": {
        "per_message": 2, "per_name": 0, "reply": 6, "system": 1,
        "tools": {
          "present": 286, "present_serial": 286, "choice_any": 120, "choice_tool": 122,
          "single_call": 24, "parallel_turn": 7, "parallel_call": 42, "per_input": 15
        }
      }
    }
  },
  "bits": [
    1091227172, 1023076728, 1065373864, 1052428339, 1051649603, 1067805198, 1064603883,
    1031829252, 1065587192, 1066870713, 1059704245, 1066825424, 1067433872, 1052628350,
    1060829432, 0, 0, 0, 0, 0, 0, 0, 1056072997
  ],
  "fit_sha256": "42bc55d08567a1b1415cdab41952da73e6ab40b2cca7dff1517a4e267b944ee3"
}
```

</details>

- Raw assignments require a raw fit. Cross-tokenizer reuse requires a matching corpus digest on
  both sides. Same-ID assignments omit that proof. Count equivalence grants estimation only.
  `training` names the labels that produced the weights, which may belong to another tokenizer.
- Single-user assignments require a same-ID request fit and an exact model with a Messages target.
  Score text jointly, add target event overhead, subtract the trained one-user baseline once and
  clamp to at least one. Apply media separately. Opus 4.7 replaces Sonnet's 2 + 6 with 5 + 6.
  Calibration requires the training ID, matching target and trained frames, one eligible user text,
  default settings and no custom override. A request fit cannot serve strict raw estimates.
  [Request scoring](../../crates/stopdividingbyfour-runtime/src/request.rs)

## 5. Resolve each generation consistently

1. Try custom, fetched, then bundled. Only a whole-model miss advances to another layer. A mask
   counts as a hit. Errors stop resolution. Hold one immutable generation for the whole request.
2. Within that generation resolve text, image, audio and video independently. Exact ID wins, then
   the longest matching prefix. A model containing `/` requires a prefix containing `/`.
   Keep original case and namespaces. Exact and prefix selectors with identical strings can coexist.
3. Apply exact masks such as `{"id":"google/gemini-4-carbon","capability":"audio"}`.
   Allow `estimate`, `image`, `audio` and `video`. Reject repeated masks and simultaneous exact
   media grants and masks. An estimate mask overrides the tokenizer assignment for this model alone.
   A disabled estimate blocks substitution. Unsupported estimates permit substitution only on
   permissive SDK paths. Retain the other capabilities, including local encoder descriptors.
4. Verify checkpoint bytes before use and require an available implementation for built-in or
   external encodings. Resolve private aliases against a pinned base once. For new alias definitions
   require explicit inheritance of request and media capabilities. Keep hosted and exact grants
   explicit. Compile aliases locally so the wire contains no inheritance chains.

Use the existing [typed media formulas](../../crates/stopdividingbyfour-registry/src/media.rs)
including video. Preserve standalone audio rates in integer tokens per milliseconds and video
soundtrack rules separately. Validate nonzero divisors and dimensions, and ordered patch, pixel and crop
bounds wherever both exist. Include video-only IDs in enumeration. A direct snapshot lookup must work
without injecting video from another generation.

## 6. Validation and cutover

Decode named objects strictly. Validate all records, including unused fits and profiles, before
constructing handles. Preserve the 4 MiB input and 512-byte ID limits. Count each fit, tokenizer,
profile, model, request-shape reference, media formula, media selector and mask against a combined
16,384-record limit. Reject duplicate selectors within a modality, invalid IDs, unresolved references,
unrecognized contracts and invalid numeric domains. Require at least one selector. Return a stable
code and JSON Pointer, for example `unknown_profile` at `/models/0/requests/chat`.
A rejected refresh preserves the active generation.

**Release gates**

- Generate the closed JSON Schema and TypeScript unions from the Rust records. Run the same
  semantic validator for authored and downloaded data. Check deterministic output after shuffling
  groups and calibration writes to the second of two groups for the same provider.
- Exercise native, WASM, Python and server paths with identical lookup and request fixtures.
  Reject duplicate keys, positional records, unknown shapes, stale training hashes, nonfinite
  coefficients, reversed bounds and a charge of 65,536. Accept a target-only edit.
- Compare bundled and downloaded totals for all existing provider fixtures. For Grok 4.7 with two
  calls and replies, changing only `extra_call` from 2 to 3 must move overhead from 1265 to 1266
  while the old handle retains 1265. A prefix-only GPT-5 variant gets no exact-ID request profile.
  A one-minute `vertex_ai/gemini-embedding-2` video costs 6060 versus 2112 for the bare ID.
- Use revision 14 if revision 13 is still current at cutover. Otherwise use the next free revision.
  Ship the readers, bundled data and publisher together for this one pre-launch reset. Strict older
  readers reject the new fields and rule IDs. Verify the candidate against the release builds before
  replacing `latest.json`. Retain the prior reader and snapshot together for rollback.

After cutover, increment `version` for data edits under supported contracts. New semantics require
new contract IDs and supporting readers. Future breaking wire changes follow the
[major-version policy](README.md#what-to-version).
