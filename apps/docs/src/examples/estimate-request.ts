import { estimateMessages } from 'stopdividingbyfour';

const body = {
  model: 'claude-sonnet-5-5',
  max_tokens: 1024,
  system: 'Answer in one sentence.',
  messages: [{ role: 'user', content: 'What is a token?' }],
};

const estimate = estimateMessages(body);
console.log(estimate.total, estimate.overhead, estimate.calibrated);
