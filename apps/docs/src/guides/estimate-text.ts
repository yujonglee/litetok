import { estimateText } from 'stopdividingbyfour';

const result = estimateText('gpt-4o', 'Hello, world!');
console.log(result.count, result.estimator, result.fallback);
