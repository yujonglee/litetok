import { number } from '@stopdividingbyfour/notebook-core/format';
import * as Cell from '@stopdividingbyfour/notebook-react/cell';
import { useState } from 'react';
import { Model } from 'stopdividingbyfour/wasm';
import { tokenCount } from '../../lib/naive';
import { LiveSummary } from './LiveSummary';
import { Choice, TokenBar, TokenLegend } from './TokenBar';

const videoModels = [new Model('gemini-2.5-flash'), new Model('gemini-3.8-flash')];
const audioModels = [...videoModels, new Model('gpt-realtime')];
const maxSeconds = 120;
const audioMaximum = Math.max(...audioModels.map((model) => model.countAudio(maxSeconds * 1000)));

export function AudioTokens() {
  const [seconds, setSeconds] = useState(60);

  return (
    <Cell.Content data-slot="audio-tokens" className="@container text-xs tabular-nums">
      <Cell.Header>
        <label className="flex grow items-center gap-3 font-medium sm:max-w-sm">
          Duration
          <input
            type="range"
            min={1}
            max={maxSeconds}
            value={seconds}
            aria-valuetext={seconds === 1 ? '1 second' : `${seconds} seconds`}
            onChange={(event) => setSeconds(event.currentTarget.valueAsNumber)}
            className="h-6 min-w-16 flex-1 cursor-pointer rounded-sm accent-primary outline-hidden focus-visible:ring-2 focus-visible:ring-ring"
          />
          <span aria-hidden="true" className="w-12 text-right font-mono text-sm font-semibold text-primary">
            {seconds} s
          </span>
        </label>
        <span className="font-medium">Input tokens</span>
      </Cell.Header>
      <LiveSummary>
        {audioModels.map((model) => `${model.id}: ${tokenCount(model.countAudio(seconds * 1000))}`).join('. ')}
      </LiveSummary>
      <div className="space-y-4 p-3.5 sm:p-5">
        {audioModels.map((model) => (
          <TokenBar key={model.id} maximum={audioMaximum} primary={model.countAudio(seconds * 1000)}>
            <div className="font-mono font-medium">{model.id}</div>
            <div className="text-muted-foreground">{model.countAudio(1000)} tokens per second</div>
          </TokenBar>
        ))}
      </div>
    </Cell.Content>
  );
}

const durationMs = 60_000;
const frameRates = [0.5, 1, 2] as const;
const resolutions = ['low', 'default', 'high'] as const;
const videoMaximum = Math.max(
  ...videoModels.map((model) => model.countVideo(durationMs, 'high', Math.max(...frameRates), true)),
);

export function VideoTokens() {
  const [fps, setFps] = useState<(typeof frameRates)[number]>(1);
  const [audio, setAudio] = useState(true);
  const frames = (durationMs / 1000) * fps;

  return (
    <Cell.Content data-slot="video-tokens" className="@container text-xs tabular-nums">
      <Cell.Header>
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <Choice label="Frames per second" options={frameRates} value={fps} onChange={setFps} />
          <label className="flex cursor-pointer items-center gap-1.5 font-medium">
            <input
              type="checkbox"
              checked={audio}
              onChange={(event) => setAudio(event.currentTarget.checked)}
              className="accent-primary"
            />
            Include audio
          </label>
        </div>
        <TokenLegend primary="Frames and timestamps" extra="Audio" />
      </Cell.Header>
      <LiveSummary>
        {videoModels
          .map((model) => {
            const totals = resolutions.map(
              (resolution) => `${resolution} ${tokenCount(model.countVideo(durationMs, resolution, fps, audio))}`,
            );
            return `${model.id}: ${totals.join(', ')}`;
          })
          .join('. ')}
      </LiveSummary>
      <div className="space-y-4 p-3.5 sm:p-5">
        <p className="font-medium">
          {durationMs / 1000} seconds × {fps} fps = {frames} frames
        </p>
        {videoModels.map((model) => (
          <div key={model.id} className="space-y-2.5">
            <div className="font-mono font-medium">{model.id}</div>
            {resolutions.map((resolution) => {
              const visual = model.countVideo(durationMs, resolution, fps, false);
              const total = model.countVideo(durationMs, resolution, fps, audio);
              return (
                <TokenBar key={resolution} maximum={videoMaximum} primary={visual} extra={total - visual}>
                  <span className="block capitalize @md:inline-block @md:w-14">{resolution}</span>
                  <span className="text-muted-foreground">{number(visual / frames)} tokens per frame</span>
                </TokenBar>
              );
            })}
          </div>
        ))}
      </div>
    </Cell.Content>
  );
}
