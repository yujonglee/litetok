import { TextTokenizer } from 'stopdividingbyfour';

const tokenizer = new TextTokenizer('o200k_base');
tokenizer.countEstimate('Hello, world!');
