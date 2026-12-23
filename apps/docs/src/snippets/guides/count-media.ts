import { Model } from 'stopdividingbyfour';

console.log(new Model('gpt-5.1').countImage(1920, 1080, 'high')); // 910

const gemini = new Model('gemini-3.8-flash');
console.log(gemini.countAudio(60_000)); // 1500
console.log(gemini.countVideo(60_000)); // 6000
console.log(gemini.countVideo(60_000, 'default', 2, false)); // 9000
