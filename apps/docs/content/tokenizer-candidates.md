# Tokenizer candidates

Inputs for adding tokenizers to the registry, kept from the 3 December 2026 survey (the raw
`research/` folder was removed afterwards). Nothing here is shipped or trusted by the build: a
candidate becomes supported only through a `crates/stopdividingbyfour-registry/tokenizers/<name>/tokenizer.toml` entry, a successful
`train tokenizer <name>` (eligibility, digit rule, MAPE gate) and its golden data.

## Hosted model tokenizer survey

Checked 3 December 2026. These are representative text model IDs a gateway might route to. Each row records the most useful reference found in provider documentation, SDK source, or provider-published artifacts. “Unverified” means the sources checked did not establish a model-specific local mapping. Only the linked Claude experiment used live API labels in this project. A local tokenizer can count a text string exactly while the provider also counts message framing, tools, or media.

| Model | Local text tokenizer and family | Available training or evaluation labels |
|---|---|---|
| OpenAI `gpt-4`, `gpt-4o`, `gpt-5` | BPE. The first maps to `cl100k_base`, the other two to `o200k_base`. | Local token IDs and bytes. The Responses API also counts structured input. [tiktoken mapping](https://github.com/openai/tiktoken/blob/main/tiktoken/model.py) · [Request counts](https://developers.openai.com/api/docs/guides/token-counting) |
| OpenAI `gpt-6.2-astra` | Unverified. The tiktoken mapping checked lists no GPT-6 entry or prefix. | OpenAI documents request totals for this exact model. [tiktoken mapping](https://github.com/openai/tiktoken/blob/main/tiktoken/model.py) · [API example](https://developers.openai.com/api/reference/python/resources/responses/subresources/input_tokens/methods/count) |
| Anthropic `claude-sonnet-5-5` | Family and current local tokenizer unverified. Anthropic describes its published tokenizer as inaccurate for Claude 3 and later. | `count_tokens` returns an estimated request total. The [Sonnet experiment](../../../crates/stopdividingbyfour-train/research/claude_counts/README.md) used single-user-message counts. [Legacy tokenizer](https://github.com/anthropics/anthropic-tokenizer-typescript) · [Counting API](https://platform.claude.com/docs/en/build-with-claude/token-counting) |
| Google `gemini-2.5-pro`, `gemini-2.5-flash`, `gemini-2.5-flash-lite` | The SDK maps all three to its Gemma 3 SentencePiece file. Its SHA-256 matched the SDK pin, and its serialized trainer field specifies BPE. | Local text IDs and pieces. The three model names share one pinned tokenizer artifact. [SDK loader](https://github.com/googleapis/python-genai/blob/3a01abf80df8a3f81afb987dea035d4eac33d3a3/google/genai/_local_tokenizer_loader.py) · [SentencePiece enum](https://github.com/google/sentencepiece/blob/master/src/sentencepiece_model.proto) |
| Google `gemini-3.5-flash`, `gemini-3.1-flash-lite`, `gemini-3.1-pro-preview` | The SDK maps these to `google/gemma-4-E4B-it`. Its tokenizer JSON declares BPE. | Local text IDs. Verify normalization and alignment with original input bytes before fitting the boundary table. [SDK loader](https://github.com/googleapis/python-genai/blob/3a01abf80df8a3f81afb987dea035d4eac33d3a3/google/genai/_local_tokenizer_loader.py) · [Tokenizer](https://huggingface.co/google/gemma-4-E4B-it/blob/main/tokenizer.json) |
| Google `gemini-3.6-flash`, `gemini-3.8-flash` | Local mappings unverified in the same SDK loader. | Google Cloud lists these models for hosted token listing. Its `computeTokens` example returns token IDs and bytes for text. The Gemini Developer API offers `countTokens`. [Cloud token listing](https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/capabilities/list-token) · [Developer API](https://ai.google.dev/api/tokens) |
| xAI `grok-4.20-non-reasoning` | Local mapping and algorithm unverified. xAI publishes a separate Grok 2 vocabulary. | The official SDK example returns IDs and byte pieces for this exact Grok 4.20 model. [SDK example](https://github.com/xai-org/xai-sdk-python/blob/main/examples/sync/tokenizer.py) · [Grok 2 artifact](https://huggingface.co/xai-org/grok-2/blob/main/tokenizer.tok.json) |
| Amazon `amazon.nova-2-lite-v1:0` | Local tokenizer and algorithm unverified. | Bedrock marks preflight token counting unsupported on the model card. Completed Converse requests report `usage.inputTokens`, so existing inference records can supply request-total labels. [Model capabilities](https://docs.aws.amazon.com/bedrock/latest/userguide/model-card-amazon-nova-2-lite.md) · [Usage field](https://docs.aws.amazon.com/bedrock/latest/APIReference/API_runtime_TokenUsage.html) |
| Cohere `command-a-plus-05-2026` | Cohere documents BPE and publishes a per-model tokenizer URL. | Local token IDs after download. The hosted tokenize endpoint can also return token strings and IDs. [Cohere tokenizer guide](https://docs.cohere.com/v2/docs/tokens-and-tokenizers) |
| Meta Llama 3, Qwen3-8B, DeepSeek-V3.2, Mistral NeMo 2407 | Each publisher provides a local tokenizer. Llama 3 uses tiktoken BPE, Qwen3 uses byte-level BPE, DeepSeek's JSON declares BPE, and NeMo uses Tekken BPE. | Use the artifact for the named checkpoint. Several related checkpoints already have measured count-equivalence results below. [Meta](https://github.com/meta-llama/llama3/blob/main/llama/tokenizer.py) · [Qwen](https://qwen.readthedocs.io/en/latest/getting_started/concepts.html#byte-level-byte-pair-encoding) · [DeepSeek](https://huggingface.co/deepseek-ai/DeepSeek-V3.2/blob/main/tokenizer.json) · [Mistral](https://huggingface.co/mistralai/Mistral-Nemo-Instruct-2407) |
| Moonshot Kimi K2.5 | Public tiktoken ranks plus model-specific preprocessing. | Run the published wrapper to obtain local labels. Reusing only the ranks can change counts. [Model files](https://huggingface.co/moonshotai/Kimi-K2.5/tree/main) |

For stopdividingbyfour, Grok 4.20 and Gemini 3.6 Flash are the clearest tests of training from hosted token pieces. On a sample containing whitespace, combining marks and multibyte scripts, concatenate the returned bytes and compare with the original UTF-8. If each token spans a nonempty slice and the whole input matches, cumulative byte lengths give exactly the starts consumed by the [existing trainer](../../../crates/stopdividingbyfour-train/src/labels.rs). With request totals alone, fit the existing text features as in the Claude experiment and evaluate each message format separately.

## Count-equivalence groups

Seven tiktoken encodings and 34 Hugging Face `tokenizer.json` files were run on the same 596
validation texts (corpus sha256 `541a0a101cfd8f53097861174e108df24bc7ffb2a0963526467126761f261297`). Tokenizers in
one row returned the same count on every text, 25 groups in all. Matching counts on a finite
corpus nominate a shared registry entry; they do not prove one. Byte-identical files
(Qwen3.5/3.6, MiniMax M2/M2.5) are the strong case. DeepSeek V3, R1 and V4-Pro returned identical
token IDs but ship different added-token tables.

"o200k proxy" is the MAPE of using exact o200k counts for that tokenizer: the error a caller gets
from picking the nearest shipped tokenizer instead of the right one, before any estimator error.

| Tokenizers | Tokens | o200k proxy | Model | Normalizer | Pre-tokenizer |
|---|---:|---:|---|---|---|
| `google-t5/t5-small` | 46,980 | 99.6% | Unigram | Precompiled | WhitespaceSplit, Metaspace |
| `MiniMaxAI/MiniMax-M2`, `MiniMaxAI/MiniMax-M2.5` | 47,332 | 12.0% | BPE | NFC | Split, ByteLevel |
| `FacebookAI/xlm-roberta-base` | 49,922 | 17.7% | Unigram | Precompiled | WhitespaceSplit, Metaspace |
| `Qwen/Qwen3.5-9B`, `Qwen/Qwen3.6-35B-A3B` | 50,207 | 13.2% | BPE | NFC | Split, ByteLevel |
| `o200k_base`, `o200k_harmony`, `openai/gpt-oss-20b` | 52,155 | 0.0% | tiktoken | — | — |
| `deepseek-ai/DeepSeek-V3`, `deepseek-ai/DeepSeek-R1`, `deepseek-ai/DeepSeek-V4-Pro` | 52,342 | 9.6% | BPE | — | Split, Split, Split, ByteLevel |
| `google/gemma-4-E2B-it` | 52,508 | 12.5% | BPE | Replace | Split |
| `deepseek-ai/DeepSeek-R1-Distill-Llama-8B`, `HuggingFaceTB/SmolLM3-3B` | 52,967 | 5.3% | BPE | — | Split, ByteLevel |
| `mistralai/Mistral-Nemo-Base-2407`, `nvidia/NVIDIA-Nemotron-3-Nano-30B-A3B-BF16` | 53,584 | 7.9% | BPE | — | Split, ByteLevel |
| `Qwen/Qwen2.5-7B`, `Qwen/Qwen3-8B`, `deepseek-ai/DeepSeek-R1-Distill-Qwen-7B` | 54,559 | 10.1% | BPE | NFC | Split, ByteLevel |
| `zai-org/GLM-4.5`, `zai-org/GLM-5` | 54,826 | 8.0% | BPE | — | Split, ByteLevel |
| `LiquidAI/LFM2-1.2B` | 57,917 | 11.7% | BPE | — | Split, ByteLevel |
| `baidu/ERNIE-4.5-0.3B-PT` | 63,140 | 17.9% | BPE | Replace | — |
| `tencent/Hunyuan-A13B-Instruct` | 66,149 | 18.7% | BPE | — | Split, ByteLevel |
| `bigcode/starcoder2-3b` | 71,367 | 23.6% | BPE | — | Digits, ByteLevel |
| `ibm-granite/granite-3.3-8b-instruct` | 71,638 | 23.8% | BPE | — | ByteLevel |
| `cl100k_base`, `microsoft/phi-4`, `allenai/OLMo-2-1124-7B` | 72,785 | 20.9% | tiktoken | — | — |
| `mistralai/Mistral-7B-v0.1` | 78,730 | 29.3% | BPE | — | Metaspace |
| `Nexusflow/Starling-LM-7B-beta`, `upstage/SOLAR-10.7B-v1.0` | 78,771 | 29.6% | BPE | Prepend, Replace | — |
| `google-bert/bert-base-uncased` | 79,075 | 29.8% | WordPiece | BertNormalizer | BertPreTokenizer |
| `EleutherAI/pythia-70m` | 82,625 | 28.9% | BPE | NFC | ByteLevel |
| `Snowflake/snowflake-arctic-instruct` | 85,926 | 32.2% | BPE | Prepend, Replace | — |
| `tiiuae/falcon-7b` | 103,409 | 37.3% | BPE | — | Punctuation, ByteLevel, Digits, Split |
| `p50k_base`, `p50k_edit` | 111,043 | 40.0% | tiktoken | — | — |
| `gpt2`, `r50k_base` | 114,263 | 43.4% | tiktoken | — | — |

The `llama3` registry entry (`NousResearch/Meta-Llama-3.1-8B`) was pinned after this survey and
is not in the table. R1-Distill-Llama-8B and SmolLM3-3B are expected to share its counts; check
before aliasing.

## Eligibility, as observed

The original BPE labeler requires pieces that reproduce the input bytes. The current trainer also supports a Hugging Face offset labeler and a provider request-count source. The survey found these cases:

- BERT WordPiece and T5 Unigram train through the offset labeler but are not in the registry. Their pinned tokenizers can drop or rewrite text. A single space counts as zero.
- SentencePiece-style BPE with `Prepend`/`Replace` normalizers and no ByteLevel step
  (Mistral-7B-v0.1, Starling, SOLAR, Arctic, ERNIE 4.5). Gemma 4 also uses `Replace` + `Split`
  without ByteLevel, so it needs a byte-offset labeler before it can train.
- Kimi K2/K2.5: a tiktoken rank file plus a custom Python wrapper that pre-processes text. Needs
  the full wrapper reproduced (or a label-file contract), not the rank file alone. Reference:
  `moonshotai/Kimi-K2-Instruct@fd1984e2b7a3350dbf7305fe73a4ede25c14de50/tokenization_kimi.py`.

Digit handling differs widely (`0123456789`: o200k 4, Qwen3 10, GLM-5 7, Mistral-7B 11), which is
why the digit rule is proven per tokenizer.

## Pinned revisions

`sha256` is the sha256 of the pinned `tokenizer.json` as fetched during the survey. The trainer
verifies it on download, so a wrong value fails loudly.

| Repo | Revision | sha256 |
|---|---|---|
| `Qwen/Qwen2.5-7B` | `d149729398750b98c0af14eb82c78cfe92750796` | `c0382117ea329cdf097041132f6d735924b697924d6f6fc3945713e96ce87539` |
| `Qwen/Qwen3-8B` | `b968826d9c46dd6066d109eabc6255188de91218` | `aeb13307a71acd8fe81861d94ad54ab689df773318809eed3cbe794b4492dae4` |
| `Qwen/Qwen3.5-9B` | `c202236235762e1c871ad0ccb60c8ee5ba337b9a` | `5f9e4d4901a92b997e463c1f46055088b6cca5ca61a6522d1b9f64c4bb81cb42` |
| `deepseek-ai/DeepSeek-V3` | `e815299b0bcbac849fa540c768ef21845365c9eb` | `621ac2e32d0dba658404412318818aaa8ce8cda492e59830109d8da6b517fb41` |
| `deepseek-ai/DeepSeek-R1` | `56d4cbbb4d29f4355bab4b9a39ccb717a14ad5ad` | `ecb6f9fc369894346f0511f4074ca75cee5cd5f3b06d02f1ba35fcd39f8e121d` |
| `deepseek-ai/DeepSeek-R1-Distill-Qwen-7B` | `916b56a44061fd5cd7d6a8fb632557ed4f724f60` | `88145e3c3249adc2546ede277e9819d6e405e19072456e4b521cbc724bd60773` |
| `deepseek-ai/DeepSeek-R1-Distill-Llama-8B` | `6a6f4aa4197940add57724a7707d069478df56b1` | `b9c9eb63a8e03059914880f918cd28a880dec8b6e15e4461e1ff677e3743dbb8` |
| `deepseek-ai/DeepSeek-V4-Pro` | `b5968e9190ef611bbf34a7229255be88a0e937c1` | `8f9f37ca37fdc4f5fd36d5cf4d3b0e8392edb4e894fd10cc0d70b4957c8633cf` |
| `zai-org/GLM-4.5` | `cbb2c7cfb52fa128a9660cb1a7a78e017899e115` | `9340665016419c825c4bdabbcc9acc43b7ca2c68ce142724afa829abb1be5efd` |
| `MiniMaxAI/MiniMax-M2` | `2a6104622dd83ee7e424e7d218736021a56745bd` | `757622126525aeeb131756849d93298070ff3f0319c455ec8c5bb0f6b1cebbe8` |
| `microsoft/phi-4` | `2db69c1c3e91a05d2c64a3185acfbaf36f744e25` | `9f38d05d9d25756bb2f181ab5a0cebcd59e638df10336fc7ed1010f7296d0298` |
| `allenai/OLMo-2-1124-7B` | `7df9a82518afdecae4e8c026b27adccc8c1f0032` | `73fd5254624f39a88e3faac6a8e11300fc3c735ed37880d4f4f08db898eaecca` |
| `ibm-granite/granite-3.3-8b-instruct` | `51dd4bc2ade4059a6bd87649d68aa11e4fb2529b` | `91168e938f05796aa6dcca7e485e4b30ab52785320c7a6391ecef86e6c84681e` |
| `HuggingFaceTB/SmolLM3-3B` | `a07cc9a04f16550a088caea529712d1d335b0ac1` | `7b6a500b662a34eb3f0374db856ba4ad7de4c81040571d78dc0d357238930005` |
| `LiquidAI/LFM2-1.2B` | `40f3da0d0164913923aee9462c23077868b816a3` | `98cff83b4f6d7e9d8929bebc62b07e92cf1b3f99c80d16bafe8b84a75448f40b` |
| `EleutherAI/pythia-70m` | `a39f36b100fe8a5377810d56c3f4789b9c53ac42` | `c24618a1b3e6a38167beff1c72cffd126c3a66254347304b50547d12c5f25624` |
| `google-t5/t5-small` | `df1b051c49625cf57a3d0d8d3863ed4d13564fe4` | `d2acde0d8d71dd30a711834b07781b9c89feaac33fd332f60507699282740066` |
| `google-bert/bert-base-uncased` | `86b5e0934494bd15c9632b12f734a8a67f723594` | `ce64fce797c24f68df90b40a3f74f579b336a493db14bd583fd520ea0d8c9a98` |
| `FacebookAI/xlm-roberta-base` | `e73636d4f797dec63c3081bb6ed5c7b0bb3f2089` | `a898ea75433890f6610f4e470b8ebeb0c21dce5c8dd61f892eb09eb5919d2e2c` |
| `bigcode/starcoder2-3b` | `733247c55e3f73af49ce8e9c7949bf14af205928` | `6190a6649d90a7fe35bfed8bff990c3e7aafc3cfa5beea185045f03f0890402b` |
| `tiiuae/falcon-7b` | `ec89142b67d748a1865ea4451372db8313ada0d8` | `d6c5cdac1421ea998722aa88ea1cb630b2a9ec63bf8a85331bb3d9d321507186` |
| `mistralai/Mistral-Nemo-Base-2407` | `a4477a2f977929a969745b69bbd62e03043551a5` | `e11c71726323d33da7b8d6f6f269f1988931c0a52b7122bcdd8c05042974e0db` |
| `mistralai/Mistral-7B-v0.1` | `27d67f1b5f57dc0953326b2601d68371d40ea8da` | `11c08db21487c885d8c792180f0be237f6a261b89a46f128a6a80a3aa4bd1720` |
| `google/gemma-4-E2B-it` | `4adf15748de9e1a0097b6274cee9c15836c41c37` | `ab26b2add729e6f645bd869f228f14190a06615538f3be6f7786f33d13d78ad2` |
| `baidu/ERNIE-4.5-0.3B-PT` | `b565cf6caebdb7a1eadf00100857b1ed5e044f12` | `4e5b4d49475d27c7ef7a61eea2d675f9cc013e91e3ddb5e06d964f5027c1814a` |
| `tencent/Hunyuan-A13B-Instruct` | `290ddb9a56ed23c2c83a1c8081533e58925df952` | `4185389a69284fdd3ebf737c6120bbeee36cbed9763151fa5bac5986a39e05d4` |
| `Qwen/Qwen3.6-35B-A3B` | `345d467b117d1fd5eda9b879a5988de9ae5f47a7` | `5f9e4d4901a92b997e463c1f46055088b6cca5ca61a6522d1b9f64c4bb81cb42` |
| `zai-org/GLM-5` | `c183ef8c61faee82855eca1ed9bb3a9a7ce3b0b2` | `19e773648cb4e65de8660ea6365e10acca112d42a854923df93db4a6f333a82d` |
| `MiniMaxAI/MiniMax-M2.5` | `36f171c15db66576b4b40a4011eb77fe9ac770c2` | `757622126525aeeb131756849d93298070ff3f0319c455ec8c5bb0f6b1cebbe8` |
| `openai/gpt-oss-20b` | `6cee5e81ee83917806bbde320786a8fb61efebee` | `0614fe83cadab421296e664e1f48f4261fa8fef6e03e63bb75c20f38e37d07d3` |
| `nvidia/NVIDIA-Nemotron-3-Nano-30B-A3B-BF16` | `bf77c3174f68ad409e1c2aa60daeb46e32d1c606` | `c6021eb6847e682f89aa52d5eb6e8c7d902a23acfc8137e25211cf84828f1592` |
| `Nexusflow/Starling-LM-7B-beta` | `39a4d501472dfede947ca5f4c5af0c1896d0361b` | `bf5305ee08ab38eba9028485a56093475343ba3e4834592a0b75f2d91b544c7d` |
| `Snowflake/snowflake-arctic-instruct` | `be318cae5aba5291208f27d30991a5150500887d` | `7880d52ee8fec5458fb8f5e1647577d9473c8d6821a9ecc956c8af05b7fbcac6` |
| `upstage/SOLAR-10.7B-v1.0` | `5a06298f374dae1fb918d73fba72c7722ce71d36` | `fc4f0bd70b3709312d9d1d9e5ba674794b6bc5abc17429897a540f93882f25fc` |
