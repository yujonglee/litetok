import { TextTokenizer } from 'stopdividingbyfour';

const conversation = new TextTokenizer('o200k_base').prefix();
conversation.append('You are a helpful assistant.\n');
conversation.append('What is a token?\n');

const draft = conversation.fork();
draft.append('A token is a piece of text.\n');

console.log(conversation.estimate(), draft.estimate());
