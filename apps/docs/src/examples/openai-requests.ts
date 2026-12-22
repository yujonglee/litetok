import { estimateChatCompletions, estimateResponses } from 'stopdividingbyfour';

const chat = estimateChatCompletions({
  model: 'gpt-4o',
  messages: [{ role: 'user', content: 'What is a token?' }],
});
const response = estimateResponses({
  model: 'gpt-4o',
  input: 'What is a token?',
});

console.log(chat.total, response.total);
