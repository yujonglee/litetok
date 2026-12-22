import { TextTokenizer } from 'stopdividingbyfour';

const tokenizer = new TextTokenizer('o200k_base');

function newestThatFit(messages: string[], limit: number): string[] {
  const kept: string[] = [];
  let used = 0;
  for (const message of [...messages].reverse()) {
    used += tokenizer.countEstimate(message);
    if (used > limit) break;
    kept.unshift(message);
  }
  return kept;
}

console.log(newestThatFit(['A long introduction.', 'Hello!', 'Hi there.'], 8));
