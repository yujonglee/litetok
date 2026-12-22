import { audioSpecs, imageSpecs, requestModels, tokenizers } from 'stopdividingbyfour';

console.log(tokenizers());
console.log(requestModels().length);
console.log(imageSpecs().length, audioSpecs().length);
