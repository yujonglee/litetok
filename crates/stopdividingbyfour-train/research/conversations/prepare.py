"""Prepare public text-only, multi-turn request replays. Write only into the specified local directory."""

import argparse
import gzip
import hashlib
import json
import os
from contextlib import ExitStack, contextmanager
from pathlib import Path
from urllib.request import urlretrieve

import pyarrow.parquet as pq
from transformers import AutoTokenizer

DATA_REV = "7d6490e462285cf85d91eabea0f9a954fbddcd1f"
SHARDS = {
    0: "abec2a13129db8c0e6a2d3a51ff12644873c748205a6fdf6551fbcb34430e51c",
    13: "440be579bf012a6e98d179b8dd0bedd73634e5527f7000c067d19c88b5cefa6c",
}
MODELS = {
    "qwen3": ("Qwen/Qwen3-8B", "b968826d9c46dd6066d109eabc6255188de91218"),
    "llama3": (
        "NousResearch/Meta-Llama-3.1-8B-Instruct",
        "d10aef7999a2b5ba950ab3974312feeedbfe0b77",
    ),
}


def download(path, url):
    if not path.exists():
        temp = path.with_suffix(".part")
        urlretrieve(url, temp)
        temp.replace(path)


def tokenizer(key, work):
    repo, rev = MODELS[key]
    folder = work / key
    folder.mkdir(exist_ok=True)
    for name in ["tokenizer_config.json", "tokenizer.json"]:
        download(folder / name, f"https://huggingface.co/{repo}/resolve/{rev}/{name}")
    return AutoTokenizer.from_pretrained(str(folder), local_files_only=True)


def digest(text):
    return hashlib.sha256(text.encode()).hexdigest()


@contextmanager
def output_files(work, models, suffix):
    paths = {key: work / f"{key}{suffix}.jsonl.gz" for key in models}
    temporary = {key: path.with_suffix(".gz.part") for key, path in paths.items()}
    with ExitStack() as stack:
        yield {
            key: stack.enter_context(gzip.open(path, "wt", compresslevel=1))
            for key, path in temporary.items()
        }
    for key, path in paths.items():
        os.replace(temporary[key], path)


def write_batch(requests, ids, models, writers):
    for k, model in models.items():
        rendered = model.apply_chat_template(
            requests, tokenize=False, add_generation_prompt=True
        )
        labels = model.backend_tokenizer.encode_batch_fast(
            rendered, add_special_tokens=False
        )
        for (uid, opening, split), text, encoded in zip(
            ids, rendered, labels, strict=True
        ):
            row = {
                "id": uid,
                "group": opening,
                "split": split,
                "text": text,
                "count": len(encoded),
            }
            writers[k].write(json.dumps(row, ensure_ascii=False) + "\n")


def prepare_agents(work, models):
    rev = "68195a1450865274106246d0d0296a1d6807b88e"
    path = work / "agent.parquet"
    download(
        path,
        f"https://huggingface.co/datasets/nebius/SWE-agent-trajectories/resolve/{rev}/data/train-00000-of-00012.parquet",
    )
    with path.open("rb") as f:
        assert (
            hashlib.file_digest(f, "sha256").hexdigest()
            == "5a395e8c7bb8ddc4b8f4d268506b3a0e2cf9b5ec3922600117322fe788067a13"
        )
    with output_files(work, models, "-agent") as writers:
        seen = set()
        for batch in pq.ParquetFile(path).iter_batches(
            batch_size=32, columns=["instance_id", "trajectory"]
        ):
            requests, ids = [], []
            for row in batch.to_pylist():
                history = row["trajectory"]
                users = [i for i, m in enumerate(history) if m["role"] == "user"]
                if len(users) < 2:
                    continue
                history = history[: users[-1] + 1]
                if any(m["role"] not in ("system", "user", "ai") for m in history):
                    continue
                history = [
                    {
                        "role": "assistant" if m["role"] == "ai" else m["role"],
                        "content": (m["system_prompt"] or m["text"])
                        if m["role"] == "system"
                        else m["text"],
                    }
                    for m in history
                ]
                uid = digest(json.dumps(history, ensure_ascii=False, sort_keys=True))
                if uid not in seen:
                    requests.append(history)
                    ids.append((uid, digest(row["instance_id"]), "agent"))
                    seen.add(uid)
            if requests:
                write_batch(requests, ids, models, writers)
    print(f"Prepared {len(seen)} unique multi-turn SWE-agent replays")


def prepare_longbench(work, models):
    # An independent length stress set. Use one question per intact, unique context.
    path = work / "longbench.json"
    rev = "2b48e494f2c7a2f0af81aae178e05c7e1dde0fe9"
    download(
        path,
        f"https://huggingface.co/datasets/zai-org/LongBench-v2/resolve/{rev}/data.json",
    )
    with path.open("rb") as f:
        assert (
            hashlib.file_digest(f, "sha256").hexdigest()
            == "15d61c22d92c96900b3c4948b6aeea218d3214b676a65df48e7b8555604c7fe2"
        )
    with output_files(work, models, "-longbench") as writers:
        seen = set()
        with path.open() as f:
            for row in json.load(f):
                context = row["context"]
                if not 200_000 <= len(context.encode()) <= 900_000:
                    continue
                key = digest(context)
                if key in seen:
                    continue
                seen.add(key)
                choices = "\n".join(
                    f"{letter}. {row['choice_' + letter]}" for letter in "ABCD"
                )
                content = f"{context}\n\n{row['question']}\n{choices}"
                request = [{"role": "user", "content": content}]
                write_batch(
                    [request], [(digest(content), key, "longbench")], models, writers
                )
    print(f"Prepared {len(seen)} unique long contexts")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    source = parser.add_mutually_exclusive_group()
    source.add_argument(
        "--longbench",
        action="store_true",
        help="prepare independent long-document requests",
    )
    source.add_argument(
        "--agents",
        action="store_true",
        help="prepare an external coding-agent test set",
    )
    source.add_argument(
        "--language-index",
        action="store_true",
        help="rebuild only the WildChat language index",
    )
    args = parser.parse_args()
    work = args.directory
    work.mkdir(parents=True, exist_ok=True)
    models = {} if args.language_index else {k: tokenizer(k, work) for k in MODELS}
    if args.longbench:
        prepare_longbench(work, models)
        return
    if args.agents:
        prepare_agents(work, models)
        return
    with output_files(work, models, "") as writers:
        languages = {}
        for number, checksum in SHARDS.items():
            filename = f"train-{number:05}-of-00014.parquet"
            path = work / filename
            download(
                path,
                f"https://huggingface.co/datasets/allenai/WildChat-1M/resolve/{DATA_REV}/data/{filename}",
            )
            with path.open("rb") as f:
                if hashlib.file_digest(f, "sha256").hexdigest() != checksum:
                    raise ValueError(f"incorrect shard checksum: {filename}")
            columns = [
                "language",
                "conversation.list.element.role",
                "conversation.list.element.content",
            ]
            for batch in pq.ParquetFile(path).iter_batches(
                batch_size=64, columns=columns
            ):
                requests, ids = [], []
                for row in batch.to_pylist():
                    history = row["conversation"]
                    users = [i for i, m in enumerate(history) if m["role"] == "user"]
                    if len(users) < 2:
                        continue
                    history = history[: users[-1] + 1]
                    if any(
                        m["role"] not in ("user", "assistant", "system")
                        or not isinstance(m["content"], str)
                        for m in history
                    ):
                        continue
                    uid = digest(
                        json.dumps(history, ensure_ascii=False, sort_keys=True)
                    )
                    if uid in languages:
                        continue
                    languages[uid] = row["language"] or "Unknown"
                    # Group branches with the same opening user message into the same split.
                    opening = digest(
                        " ".join(history[users[0]]["content"].casefold().split())
                    )
                    fold = int(opening[:8], 16) % 10
                    split = "train" if fold < 4 else "cal" if fold < 6 else "test"
                    requests.append(history)
                    ids.append((uid, opening, split))
                if not requests or args.language_index:
                    continue
                write_batch(requests, ids, models, writers)
            print(
                f"{filename}: {len(languages)} unique multi-turn requests so far",
                flush=True,
            )
        (work / "languages.json").write_text(json.dumps(languages))


if __name__ == "__main__":
    main()
