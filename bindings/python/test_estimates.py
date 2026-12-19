"""Run against both maturin develop and the installed release wheel."""

import random
import unittest

import litetok


def cases():
    yield ""
    yield "Hello, world!"
    rng = random.Random(42)
    pieces = ["a", "Z", "7", " ", "\n", "\0", "!", "é", "e\u0301", "한", "東京", "🐾"]
    widths = [0, 1, 7, 15, 16, 17, 31, 32, 33, 63, 64, 65]
    for _ in range(512):
        yield "".join(
            rng.choice(pieces) * rng.choice(widths) for _ in range(rng.randint(1, 12))
        )


class EstimateTests(unittest.TestCase):
    def test_prefixes_match_full_scans(self):
        self.assertIn("llama3", litetok.tokenizers())
        for name in litetok.tokenizers():
            tokenizer = litetok.Tokenizer(name)
            for index, text in enumerate(cases()):
                with self.subTest(tokenizer=name, case=index):
                    count = tokenizer.count_estimate(text)
                    self.assertIsInstance(count, int)
                    if text:
                        self.assertGreater(count, 0)
                    else:
                        self.assertEqual(count, 0)

                    split = len(text) // 2
                    prefix = tokenizer.prefix()
                    prefix.append(text[:split])
                    fork = prefix.fork()
                    fork.append(text[split:])
                    self.assertEqual(fork.estimate(), count)
                    self.assertEqual(prefix.estimate(), tokenizer.count_estimate(text[:split]))

    def test_single_user_messages(self):
        self.assertTrue(litetok.request_models())
        for model in litetok.request_models():
            for index, text in enumerate(cases()):
                with self.subTest(model=model, case=index):
                    if text:
                        count = litetok.estimate_single_user(model, text)
                        self.assertIsInstance(count, int)
                        self.assertGreater(count, 0)
                    else:
                        with self.assertRaisesRegex(ValueError, "nonempty user message"):
                            litetok.estimate_single_user(model, text)


if __name__ == "__main__":
    unittest.main()
