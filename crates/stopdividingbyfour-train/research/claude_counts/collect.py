"""Collect one Claude request count per public document. Reads ANTHROPIC_API_KEY from the environment."""
import concurrent.futures
import csv
import hashlib
import http.client
import json
import os
from pathlib import Path
import random
import sys
import threading
import time

HERE = Path(__file__).resolve().parent
CORPUS = HERE.parents[1] / "data/corpus"
STUDY_GROUPS = (
    "english", "arabic", "japanese", "korean", "russian", "chinese",
    "prompts", "python", "javascript", "json",
)
SNAPSHOT = "541a0a101cfd8f53097861174e108df24bc7ffb2a0963526467126761f261297"
MODEL = "claude-sonnet-5-5"
LABELS = HERE / f"{MODEL}.csv"
LOCAL = threading.local()


def samples():
    # Same order and digest as stopdividingbyfour-dataset: documents sorted by the SHA-256 of their source.
    lines = [
        line
        for group in STUDY_GROUPS
        for line in (CORPUS / f"{group}.jsonl").read_text(encoding="utf-8").split("\n")
        if line.strip()
    ]
    docs = sorted(((line, json.loads(line)) for line in lines),
                  key=lambda item: hashlib.sha256(item[1]["source"].encode()).hexdigest())
    if hashlib.sha256("".join(line + "\n" for line, _ in docs).encode()).hexdigest() != SNAPSHOT:
        raise ValueError("Expected the documented public reference corpus")
    groups = {}
    for _, doc in docs:
        groups.setdefault((doc["split"], doc["domain"]), []).append(doc)
    rng = random.Random(1901)
    rows = []
    for (split, domain), docs in sorted(groups.items()):
        take = {"train": 24, "calibration": 8, "test": 12}.get(split, 0)
        for doc in rng.sample(sorted(docs, key=lambda d: d["source"]), take):
            _, text = rng.choice(doc["samples"])
            digest = hashlib.sha256(text.encode()).hexdigest()
            rows.append((digest, split, domain, text))
    assert len(rows) == len({r[0] for r in rows}) == 440
    # Separate length stress set. All validation documents are disjoint from the other splits.
    for (split, domain), docs in sorted(groups.items()):
        if split != "validation":
            continue
        ordered = sorted(docs, key=lambda doc: doc["source"])
        for start in range(0, len(ordered), 6):
            parts = [max((text for _, text in doc["samples"]), key=len)
                     for doc in ordered[start:start + 6]]
            text = "\n\n".join(parts)
            rows.append((hashlib.sha256(text.encode()).hexdigest(), "stress", domain, text))
    assert len(rows) == len({r[0] for r in rows}) == 460
    return rows


def count(row):
    digest, _, _, text = row
    body = json.dumps({"model": MODEL, "messages": [{"role": "user", "content": text}]})
    headers = {"anthropic-version": "2023-06-01", "content-type": "application/json",
               "x-api-key": os.environ["ANTHROPIC_API_KEY"]}
    for attempt in range(6):
        if not getattr(LOCAL, "conn", None):
            LOCAL.conn = http.client.HTTPSConnection("api.anthropic.com", timeout=30)
        try:
            start = time.perf_counter()
            LOCAL.conn.request("POST", "/v1/messages/count_tokens", body, headers)
            response = LOCAL.conn.getresponse()
            data = response.read()
            ms = (time.perf_counter() - start) * 1000
            if response.status == 200:
                return digest, json.loads(data)["input_tokens"], round(ms, 2)
            if response.status != 429 and response.status < 500:
                raise ValueError(f"count_tokens HTTP {response.status}, {digest}")
            delay = float(response.getheader("retry-after") or 2 ** attempt)
        except (http.client.HTTPException, OSError):
            LOCAL.conn.close()
            LOCAL.conn = None
            delay = 2 ** attempt
        time.sleep(max(delay, 1))
    raise RuntimeError(f"count_tokens retries exhausted for {digest}")


if __name__ == "__main__":
    rows = samples()
    known = set()
    if LABELS.exists():
        with LABELS.open() as f:
            known = {row["sha256"] for row in csv.DictReader(f)}
    pending = [row for row in rows if row[0] not in known]
    if pending:
        with LABELS.open("a", newline="") as f, concurrent.futures.ThreadPoolExecutor(4) as pool:
            writer = csv.writer(f, lineterminator="\n")
            if not f.tell():
                writer.writerow(("sha256", "input_tokens", "elapsed_ms"))
            futures = [pool.submit(count, row) for row in pending]
            failed = []
            for n, future in enumerate(concurrent.futures.as_completed(futures), 1):
                try:
                    result = future.result()
                except (RuntimeError, ValueError) as exc:
                    failed.append(str(exc))
                    continue
                writer.writerow(result)
                f.flush()
                if n % 100 == 0:
                    print(f"{n}/{len(pending)}", file=sys.stderr, flush=True)
            if failed:
                raise RuntimeError("; ".join(failed))
