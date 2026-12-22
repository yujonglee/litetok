import { TextTokenizer } from 'stopdividingbyfour';

const byName = new TextTokenizer('o200k_base');
const byModel = TextTokenizer.fromModel('gpt-4o');

console.log(byName.countEstimate('Hello, world!'));
console.log(byModel.name);
