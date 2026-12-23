import { useState } from 'react';
import corpus from '../../lib/corpus-samples.ts?summary';

const number = (n: number) => n.toLocaleString('en-US');
const { languages } = corpus;
const sources: Record<string, string> = {
  wikipedia: `Wikipedia · ${languages.length} languages`,
  python: 'Python · CPython',
  c: 'C · CPython',
  rst: 'reStructuredText · CPython',
  javascript: 'JavaScript · npm CLI',
  json: 'JSON · npm manifests',
  prompt: 'Standalone prompts · Dolly',
  summary: 'Summarization · Dolly',
};
const labels: Record<string, string> = { excerpt: 'Excerpts', title: 'Titles', prompt: 'Prompts' };

function range(index: number) {
  const upper = corpus.upperBounds[index];
  const lower = corpus.upperBounds[index - 1];
  if (!lower) return `≤ ${upper}`;
  return upper ? `${number(lower + 1)}–${number(upper)}` : `> ${number(lower)}`;
}

function Share({ samples, total }: { samples: number; total: number }) {
  const percent = total ? (100 * samples) / total : 0;
  return (
    <div className="flex items-center gap-2">
      <div aria-hidden="true" className="hidden h-2 flex-1 overflow-hidden rounded-sm bg-muted sm:block">
        <div className="h-full bg-primary" style={{ width: percent + '%' }} />
      </div>
      <span className="w-12 text-right text-muted-foreground">
        {percent > 0 && percent < 0.1 ? '<0.1' : percent.toFixed(1)}%
      </span>
    </div>
  );
}

export function DatasetDistributions() {
  const [split, setSplit] = useState('all');
  const data = corpus.splits.find(({ name }) => name === split) ?? corpus;
  const wikipedia = data.sources.wikipedia;
  const editions = Object.values(data.editions);
  const largest = Math.max(...editions.map(({ samples }) => samples));
  const equalSizes = new Set(editions.map(({ documents }) => documents)).size === 1;
  return (
    <div className="space-y-6 text-sm tabular-nums">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <label className="flex items-center gap-2 font-medium">
          Split
          <select
            className="rounded-md border border-input bg-card px-3 py-2 capitalize"
            value={split}
            onChange={(event) => setSplit(event.target.value)}
          >
            <option value="all">All splits</option>
            {corpus.splits.map(({ name }) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <span aria-live="polite">
          {number(data.documents)} documents · {number(data.samples)} samples
        </span>
      </div>

      <figure>
        <figcaption className="mb-2 text-base font-medium">Source</figcaption>
        <table className="w-full text-right">
          <thead className="text-xs text-muted-foreground">
            <tr>
              <th scope="col" className="py-2 text-left font-normal">
                Collection
              </th>
              <th scope="col" className="font-normal">
                Docs
              </th>
              <th scope="col" className="px-2 font-normal sm:px-5">
                Samples
              </th>
              <th scope="col" className="font-normal sm:w-1/3">
                Share
              </th>
            </tr>
          </thead>
          <tbody>
            {Object.entries(data.sources)
              .sort(([, a], [, b]) => b.samples - a.samples)
              .map(([name, { samples, documents }]) => (
                <tr key={name} className="border-t border-border">
                  <th scope="row" className="py-2 pr-1 text-left font-normal">
                    {sources[name] ?? name}
                  </th>
                  <td>{number(documents)}</td>
                  <td className="px-2 sm:px-5">{number(samples)}</td>
                  <td>
                    <Share samples={samples} total={data.samples} />
                  </td>
                </tr>
              ))}
          </tbody>
        </table>
      </figure>

      <figure>
        <figcaption className="mb-2 text-base font-medium">Text length by sample type</figcaption>
        <table className="w-full text-right text-xs sm:text-sm">
          <thead className="text-xs text-muted-foreground">
            <tr>
              <th scope="col" className="py-2 text-left font-normal">
                Code points
              </th>
              {corpus.kinds.map(([kind]) => (
                <th scope="col" className="px-1 font-normal sm:px-3" key={kind}>
                  {labels[kind] ?? kind}
                </th>
              ))}
              <th scope="col" className="px-1 font-normal sm:px-5">
                Total
              </th>
              <th scope="col" className="hidden w-1/3 font-normal sm:table-cell">
                Share
              </th>
            </tr>
          </thead>
          <tbody>
            {data.bands.map(({ samples, kinds }, index) => (
              <tr key={range(index)} className="border-t border-border">
                <th scope="row" className="py-2 text-left font-normal">
                  {range(index)}
                </th>
                {corpus.kinds.map(([kind]) => (
                  <td
                    key={kind}
                    className={kinds[kind] ? 'bg-primary/10 px-1 sm:px-3' : 'px-1 text-muted-foreground sm:px-3'}
                  >
                    {number(kinds[kind] ?? 0)}
                  </td>
                ))}
                <td className="px-1 sm:px-5">{number(samples)}</td>
                <td className="hidden sm:table-cell">
                  <Share samples={samples} total={data.samples} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        <p className="mt-3 text-muted-foreground">
          The longest sample has {number(data.maxLength)} Unicode code points.
          {Object.entries(data.beyondExcerpt).map(([domain, count]) => (
            <span key={domain}>
              {' '}
              {number(count)} {count === 1 ? 'sample from' : 'samples from'}{' '}
              {domain === 'summary' ? 'Dolly summarization tasks' : (sources[domain] ?? domain)}{' '}
              {count === 1 ? 'exceeds' : 'exceed'} the {corpus.excerptLimit}-character excerpt limit.
            </span>
          ))}
        </p>
      </figure>

      {wikipedia && (
        <figure>
          <figcaption className="mb-2 text-base font-medium">Wikipedia languages</figcaption>
          <p className="mb-4 text-muted-foreground">
            {equalSizes && `Each edition contributes ${editions[0]?.documents} articles. `}
            Bars compare sample counts by edition. Percentages use the {number(wikipedia.samples)} Wikipedia samples in
            this selection.
          </p>
          <ul className="grid gap-x-6 gap-y-2 sm:grid-cols-2 xl:grid-cols-3">
            {languages.map(({ code, name }) => {
              const { samples, documents } = data.editions[code] ?? { samples: 0, documents: 0 };
              return (
                <li key={code} className="relative flex items-center justify-between gap-2">
                  <span className="w-21">{name}</span>
                  <span aria-hidden="true" className="h-1.5 flex-1 overflow-hidden rounded-sm bg-muted">
                    <span className="block h-full bg-chart-2" style={{ width: (100 * samples) / largest + '%' }} />
                  </span>
                  <span className="text-xs">
                    {!equalSizes && `${documents} docs · `}
                    {number(samples)}
                    <span className="sr-only"> samples</span>
                    <span className="inline-block w-12 text-right text-muted-foreground">
                      {((100 * samples) / wikipedia.samples).toFixed(1)}%
                    </span>
                  </span>
                </li>
              );
            })}
          </ul>
        </figure>
      )}
    </div>
  );
}
