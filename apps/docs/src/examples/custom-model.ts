import { type CustomModel, Estimator } from 'stopdividingbyfour';

const model: CustomModel = {
  id: 'claude-next',
  base: 'claude-sonnet-5-5',
  framing: { reply: 7, tools: { present: 310 } },
};

const estimator = new Estimator({ models: [model] });
const estimate = estimator.estimateMessages({
  model: 'claude-next',
  messages: [{ role: 'user', content: 'What is a token?' }],
});
console.log(estimate.total);
