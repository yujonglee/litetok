import { audioSpecs, imageSpecs, requestModels, tokenizers, videoSpecs } from 'stopdividingbyfour';

console.log(tokenizers());
console.log(requestModels().length);
console.log(imageSpecs().length, audioSpecs().length, videoSpecs().length);
