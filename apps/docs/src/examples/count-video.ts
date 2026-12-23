import { VideoCounter } from 'stopdividingbyfour';

const nova = VideoCounter.fromModel('amazon.nova-pro-v1:0');
console.log(nova.count(60_000));

const qwen = VideoCounter.fromModel('qwen3-vl-plus');
console.log(qwen.count(10_600, 'default', 2, false, { width: 1280, height: 720, sourceFrames: 318 }));
