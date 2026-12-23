import { estimateText } from 'stopdividingbyfour';

const estimate = estimateText('gpt-4o', 'Hello, world!');
console.log(estimate.count, estimate.estimator, estimate.fallback);
