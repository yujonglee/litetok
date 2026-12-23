import { Estimator } from 'stopdividingbyfour';

const estimator = await Estimator.fetch({
  models: [{ id: 'my-chat', base: 'claude-sonnet-5-5', framing: { reply: 7 } }],
});
const estimate = estimator.estimateMessages({
  model: 'my-chat',
  messages: [{ role: 'user', content: 'Hello, world!' }],
});
console.log(estimate.total);
