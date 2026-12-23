import hashlib
import json
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from check_corpus import check, check_fixtures, main
from collect_corpus import SPLIT_SIZES, collect, document_line
from corpus import DATA, labelled_texts, read_corpus
from groups import Candidate, Group


def document(split):
    return dict(source=split, domain="example", split=split, samples=[["excerpt", split]])


def domain_lines(domain, train_documents):
    lines = []
    for split in SPLIT_SIZES:
        for i in range(train_documents if split == "train" else 1):
            name = f"{domain} {split} {i}"
            samples = [["title", f"{name} title"], ["excerpt", f"{name} excerpt"]]
            lines.append(document_line(document(split) | dict(source=name, domain=domain, samples=samples)))
    return b"".join(lines)


class LabelOrderTest(unittest.TestCase):
    def test_fixtures_append_only_new_text_across_splits(self):
        with TemporaryDirectory() as temp:
            data = Path(temp)
            (data / "corpus").mkdir()
            (data / "corpus/a.jsonl").write_bytes(document_line(document("train")))
            (data / "fixtures.jsonl").write_text(
                '{"split":"test","tag":"a","text":" Train "}\n'
                '{"split":"train","tag":"b","text":"New text"}\n'
                '{"split":"test","tag":"c","text":"new  TEXT"}\n'
            )
            splits, _, _ = labelled_texts(data)
            self.assertEqual(splits, {"train": ["train", "New text"]})

    def test_checked_in_tiktoken_labels(self):
        labels = json.loads((DATA / "labels/o200k_base.json").read_bytes())
        splits, corpus_sha256, fixtures_sha256 = labelled_texts()
        self.assertEqual(corpus_sha256, labels["corpus_sha256"])
        self.assertEqual(fixtures_sha256, labels["fixtures_sha256"])
        self.assertEqual(splits.keys(), labels["counts"].keys())
        for split, texts in splits.items():
            counts = labels["counts"][split]
            self.assertEqual(len(texts), len(counts), split)
            # o200k_base encodes ASCII digits in groups of up to three, one token each.
            # Check label positions without downloading tokenizer ranks.
            numeric = [i for i, text in enumerate(texts) if text.isascii() and text.isdecimal()]
            if not split.startswith("legacy_"):
                self.assertTrue(numeric, split)
            for i in numeric:
                self.assertEqual(counts[i], (len(texts[i]) + 2) // 3, (split, i))


class CorpusTest(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.directory = Path(temp.name)
        self.train = self.directory / "a.jsonl"
        self.train.write_bytes(document_line(document("train")))
        self.other = self.directory / "b.jsonl"
        splits = ("test", "calibration", "validation")
        self.other.write_bytes(b"".join(document_line(document(s)) for s in splits))

    def test_texts_follow_the_label_order(self):
        rows, _ = read_corpus(self.directory)
        ordered = sorted(SPLIT_SIZES, key=lambda s: hashlib.sha256(s.encode()).hexdigest())
        self.assertEqual(rows, [(s, "example", s) for s in ordered])

    def test_formatter_preserves_text_and_is_idempotent(self):
        doc = document("train")
        doc["samples"] = [["title", "  한글\n\t "], ["excerpt", "a, b: c"]]
        raw = json.dumps(dict(reversed(doc.items())), separators=(",", ":")).encode()
        self.train.write_bytes(raw)
        with self.assertRaisesRegex(ValueError, "a.jsonl:1: .*fmt-corpus"):
            check(self.directory)
        self.assertEqual(self.train.read_bytes(), raw)
        check(self.directory, write=True)
        expected = (json.dumps(doc, ensure_ascii=False) + "\n").encode()
        self.assertEqual(self.train.read_bytes(), expected)
        check(self.directory, write=True)
        self.assertEqual(self.train.read_bytes(), expected)
        check(self.directory)

    def test_bad_record_prevents_all_writes(self):
        raw = self.train.read_bytes().replace(b"\n", b"\r\n")
        self.train.write_bytes(raw)
        valid = self.other.read_bytes()
        duplicate = valid.replace(b"{", b'{"source":"discarded",', 1)
        for bad in (valid + b"\n", valid + b"\xff\n", valid + b"{", duplicate):
            with self.subTest(bad=bad):
                self.other.write_bytes(bad)
                with self.assertRaisesRegex(ValueError, r"b\.jsonl:\d+:"):
                    check(self.directory, write=True)
                self.assertEqual(self.train.read_bytes(), raw)
                self.assertEqual(self.other.read_bytes(), bad)

    def test_schema(self):
        for patch in (
            {"source": " "},
            {"domain": None},
            {"extra": True},
            {"split": "legacy_short"},
            {"samples": []},
            {"samples": ["ab"]},
            {"samples": [["kind", "text", 1]]},
            {"samples": [["", "text"]]},
            {"samples": [["kind", "\t"]]},
        ):
            with self.subTest(patch=patch):
                self.train.write_text(json.dumps(document("train") | patch) + "\n")
                with self.assertRaisesRegex(ValueError, "a.jsonl:1:"):
                    check(self.directory, write=True)

    def test_duplicates_report_both_files(self):
        for patch in ({"source": "test"}, {"samples": [["title", "  TeST\n"]]}):
            with self.subTest(patch=patch):
                self.train.write_bytes(document_line(document("train") | patch))
                with self.assertRaisesRegex(ValueError, "b.jsonl:1.*duplicate .*a.jsonl:1"):
                    check(self.directory)

    def test_missing_split(self):
        self.train.unlink()
        with self.assertRaisesRegex(ValueError, "missing splits: train"):
            check(self.directory)

    def test_missing_split_in_one_group(self):
        self.other.write_bytes(
            self.other.read_bytes() + document_line(document("train") | dict(source="x", domain="lone", samples=[["a", "x"]]))
        )
        with self.assertRaisesRegex(ValueError, "lone: missing splits: calibration, test, validation"):
            check(self.directory)

    def test_too_few_train_documents_in_one_group(self):
        self.train.write_bytes(domain_lines("big", 3))
        self.other.write_bytes(domain_lines("small", 2))
        check(self.directory, min_train=2)
        with self.assertRaisesRegex(ValueError, "small: 2 train documents, need 3"):
            check(self.directory, min_train=3)

    @patch("sys.argv", ["check_corpus.py"])
    def test_script_requires_20_train_documents_per_domain(self):
        self.train.write_bytes(domain_lines("big", 20))
        with patch("check_corpus.PATH", self.directory):
            self.other.write_bytes(domain_lines("small", 19))
            with self.assertRaisesRegex(SystemExit, "small: 19 train documents, need 20"):
                main()
            self.other.write_bytes(domain_lines("small", 20))
            main()

    def test_adding_a_group_keeps_existing_files(self):
        def group(name):
            total = sum(SPLIT_SIZES.values()) + 1
            texts = ["shared"] + [f"{name} text {i}" for i in range(total)]
            candidates = [Candidate(f"https://example.com/{name}/{i}", "", t) for i, t in enumerate(texts)]
            return Group(name, name, lambda: candidates, excerpts=None)

        directory = self.directory / "corpus"
        one, two = group("one"), group("two")
        self.assertEqual(collect(directory, [one]), ["one"])
        before = (directory / "one.jsonl").read_bytes()
        self.assertEqual(collect(directory, [one, two]), ["two"])
        self.assertEqual((directory / "one.jsonl").read_bytes(), before)
        self.assertEqual(collect(directory, [one, two]), [])
        check(directory)
        with self.assertRaisesRegex(ValueError, "--replace: one"):
            collect(directory, [one, two], ["one"])
        with self.assertRaisesRegex(ValueError, "unknown groups: three"):
            collect(directory, [one, two], ["three"])

    def test_fixtures_validation(self):
        fixtures = self.directory / "fixtures.jsonl"
        fixtures.write_text(
            json.dumps({"split": "train", "tag": "en", "text": "hello"})
            + "\n"
            + json.dumps({"split": "legacy_short", "tag": "ws", "text": "   "})
            + "\n",
            encoding="utf-8",
        )
        check_fixtures(fixtures)

        for bad in (
            "\n",
            json.dumps({"split": "unknown", "tag": "en", "text": "hi"}) + "\n",
            json.dumps({"split": "train", "tag": " ", "text": "hi"}) + "\n",
            json.dumps({"split": "train", "tag": "en", "text": 123}) + "\n",
            json.dumps({"split": "train", "tag": "en", "text": "hi", "extra": 1}) + "\n",
        ):
            with self.subTest(bad=bad):
                fixtures.write_text(bad, encoding="utf-8")
                with self.assertRaisesRegex(ValueError, r"fixtures\.jsonl:1:"):
                    check_fixtures(fixtures)
