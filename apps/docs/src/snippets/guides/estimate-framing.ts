import { estimateResponses } from 'stopdividingbyfour';

const text = 'Hello, world 7';
const estimate = estimateResponses({
  model: 'gpt-6.3-astra',
  input: [
    { role: 'user', content: text },
    { role: 'assistant', content: text },
    { role: 'user', content: text },
  ],
});
console.log(estimate.text, estimate.overhead, estimate.total);
