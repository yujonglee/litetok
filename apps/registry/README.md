# Registry

The SDK fetches a complete catalog from `https://registry.stopdividingbyfour.com/v1/latest.json`.
The Worker serves only the latest snapshot. Each estimator keeps the data it loaded,
so a later fetch can update counts while existing handles finish with the original data.
Save the downloaded JSON locally to reuse the same catalog later.

The [registry specification](SCHEMA.md) defines shared request profiles, training identity
and independent video rules for `provider-events-v3` and `media-v3`.

## What to version

- **Data revision** (`version`). The publisher increments this number when the catalog changes. Callers can use it to identify the data in memory.
- **Wire schema** (`schema_major`). The current schema is **1** at `/v1`. A breaking format needs a new major, a separate URL namespace and readers for that major. Readers reject unknown fields, incompatible required rules and invalid references atomically.
- **SDK behavior**. The current snapshot uses `linear-v1`, `provider-events-v2-cohere` and `media-v2-cohere`. The SDK also accepts snapshots with the original v2 rules. A profile snapshot requires a reader that supports both v3 rules. Changing feature meanings or order, the pair table, numerical rules, request interpretation or media algorithms requires a new contract ID and SDK support.

## Cohere rules

The [model catalog](https://docs.cohere.com/reference/list-models) supplies direct Hugging Face
Tokenizers JSON files. Each `tokenizer_json` source pins the bytes by SHA-256. Families with the
same raw counts across the corpus can share an estimator while retaining distinct exact digests.

The `cohere` raw frame selects `first_user` or `system_user` for the first turn, then adds
`next_user` and `assistant` for subsequent messages. Images add `first_image_extra` once and
`per_image` per image. On a single text user turn with tools, `tool_user` replaces the first-turn
wrapper and `next_tool` applies to each additional tool. Zero disables the corresponding optional
image or tool frame. `strict_user`, `thinking_disabled_user`, `json_user` and `document_user`
select alternate single-turn wrappers. Each extra text document adds `next_document`.
See the [server guide](../server/README.md#cohere) for measurement limits.

`cohere_vision` selects an aspect-ratio grid for Aya or a best-fit canvas for Command.
Embed uses `smart_resize` with `small_side = "cohere"` for half-up rounding and the provider's
floating-point downscale. The reader rejects these extensions under the original v2 contracts.

## How the profile schema binds

This section describes the specified format. The current snapshot still stores framing on each model
and has `coefficients_sha256`, a digest of the coefficients alone, in place of `fit_sha256`.

Each exact model ID selects a tokenizer and maps request shapes to named profiles. For example,
Astra selects `o200k_base` for text and `oai-compact` for Chat and Responses. The profile supplies
the first-user cost for both local estimation and the measured Responses baseline.

The Rust build validates the training artifacts and generates both the bundled tables and
the wire snapshot. Each learned assignment references one fit. The trainer decides which
tokenizers [reuse weights](../../crates/stopdividingbyfour-registry/families/README.md#shared-weights).
Those with matching corpus count digests reference the same raw fit. Without matching digests,
the snapshot repeats the `bits` in a fit under the tokenizer's own ID, and `training` names the source
that was counted. A single-user fit fixes its training model, source digest and original frame
for one nonempty user message at default settings.
Edit the target frame separately. The runtime subtracts the original message and reply
overhead before applying the target, and checks both frames when reporting calibration.

`bits` holds the 23 finite binary32 coefficients as unsigned integers in SDK feature order.
`fit_sha256` covers the training metadata and the 92 little-endian coefficient bytes. The SDK multiplies and accumulates
in order in f32 and widens before rounding half up. Empty raw input counts as zero.
Nonempty counts are clamped to 1 through 2,147,483,647, with the same upper limit in input bytes.

Text, image, audio and video resolve independently, first by exact ID and then by longest eligible
prefix. Estimators resolve custom models first, then fetched models and finally bundled models
on a lookup miss. A disabled assignment masks a broader rule and stops fallback. Models can have media, exact or provider
metadata alone. The host chooses network destinations and supplies any external checkpoint
bytes for digest verification. Exact counting requires an available local encoder.

## Publish a revision

[Training](../../crates/stopdividingbyfour-train/data/README.md#train) also updates the snapshot. After any
other change to the catalog or the media rules, regenerate it and commit `public/v1/latest.json`.
The same command syncs the per-tokenizer Cargo features in the runtime, facade and
FFI crates and the feature list in the facade README. Commit those changes when
adding or removing a bundled estimator under `crates/stopdividingbyfour-registry/tokenizers/`.
CI compares the snapshot with the Rust projection and checks that the revision advances when
the catalog changes. A push to main deploys the Worker.

```sh
mise exec -- pnpm nx run @stopdividingbyfour/registry-worker:snapshot
```

## Rate limiting

Cloudflare WAF counts requests to `registry.stopdividingbyfour.com/v1/*.json`. Each Cloudflare location allows 100 requests per IP in 10 seconds. Exceeding the limit triggers a 10-second block (HTTP 429).

After editing [the rule](scripts/apply-waf.ts), run the following from the repository root with `CLOUDFLARE_API_TOKEN` scoped to Zone Read and Zone WAF Edit for `stopdividingbyfour.com`. The target updates the `registry_downloads` rule independently of Worker deployments.

```sh
mise exec -- pnpm nx run @stopdividingbyfour/registry-worker:apply-waf
```
