import { estimateMessages } from 'stopdividingbyfour';

const estimate = estimateMessages({
  model: 'claude-sonnet-5-5',
  messages: [{ role: 'user', content: 'What is a token?' }],
});
console.log(estimate.total);
