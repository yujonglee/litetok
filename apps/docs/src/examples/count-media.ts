import { AudioCounter, ImageCounter } from 'stopdividingbyfour';

const image = ImageCounter.fromModel('gpt-4o');
console.log(image.count(1024, 768));
console.log(image.count(1024, 768, 'low'));

const audio = new AudioCounter('openai-audio-10tps');
console.log(audio.count(30_000));
