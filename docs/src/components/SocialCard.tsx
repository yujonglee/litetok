export interface SocialCardShare {
  excerpt: string;
  chars: number;
  model: string;
  naive: number;
  estimate: number;
  /** Known only for OpenAI models. */
  exact?: number;
}

const BLUE = '#0117be';
const INK = '#101224';
const MUTED = '#494f69';
const RED = '#d92d20';
const BAR_WIDTH = 400;

function formatError(count: number, reference: number, match: string) {
  if (count === reference) return match;
  const percent = Math.round((Math.abs(count - reference) / reference) * 100);
  return `${percent === 0 ? '<1' : percent.toLocaleString('en-US')}% ${count > reference ? 'over' : 'under'}`;
}

function Logo({ size }: { size: number }) {
  return (
    <div style={{ display: 'flex', alignItems: 'center', gap: size / 3, color: BLUE, fontSize: size }}>
      <svg width={size} height={size} viewBox="0 0 32 32" fill={BLUE}>
        <path
          d="M4 9C9 2 14.5 16 19.5 9M12.5 23C17.5 16 23 30 28 23"
          fill="none"
          stroke={BLUE}
          strokeWidth="6.5"
          strokeLinecap="round"
        />
        <circle cx="27.5" cy="6.5" r="3.25" />
        <circle cx="4.5" cy="25.5" r="3.25" />
      </svg>
      stopdividingbyfour
    </div>
  );
}

function ShareCard({ excerpt, chars, model, naive, estimate, exact }: SocialCardShare) {
  const reference = exact ?? estimate;
  const rows = [
    {
      label: 'length ÷ 4',
      count: naive,
      prefix: '',
      note: formatError(naive, reference, exact === undefined ? 'matches' : 'exact'),
      color: naive === reference ? MUTED : RED,
    },
    {
      label: 'our estimate',
      count: estimate,
      prefix: '~',
      note: exact === undefined ? '' : formatError(estimate, exact, 'exact'),
      color: BLUE,
    },
    ...(exact === undefined ? [] : [{ label: 'exact', count: exact, prefix: '', note: 'tokens', color: INK }]),
  ];
  const longest = Math.max(...rows.map(({ count }) => count));

  return (
    <>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
        <Logo size={40} />
        <div style={{ display: 'block', lineClamp: 1, maxWidth: 560, fontSize: 30, color: MUTED }}>{model}</div>
      </div>
      <div style={{ display: 'flex', gap: 20, marginTop: 40 }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 4, width: 200, paddingTop: 6, color: MUTED }}>
          <div style={{ fontSize: 32 }}>input</div>
          <div style={{ fontSize: 24 }}>{`${chars.toLocaleString('en-US')} ${chars === 1 ? 'char' : 'chars'}`}</div>
        </div>
        <div
          style={{
            display: 'block',
            lineClamp: 3,
            wordBreak: 'break-word',
            width: 836,
            fontSize: excerpt.length > 40 ? 42 : 64,
            lineHeight: 1.25,
          }}
        >
          {excerpt}
        </div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 18, marginTop: 'auto' }}>
        {rows.map(({ label, count, prefix, note, color }) => (
          <div key={label} style={{ display: 'flex', alignItems: 'center', gap: 20, whiteSpace: 'nowrap', color }}>
            <div style={{ width: 200, fontSize: 32, color: MUTED }}>{label}</div>
            <div
              style={{
                width: Math.max(8, (BAR_WIDTH * count) / longest),
                height: 62,
                borderRadius: 8,
                background: color,
              }}
            />
            <div style={{ fontSize: 52 }}>{`${prefix}${count.toLocaleString('en-US')}`}</div>
            <div style={{ fontSize: 28 }}>{note}</div>
          </div>
        ))}
      </div>
    </>
  );
}

export function SocialCard({ share }: { share?: SocialCardShare }) {
  return (
    <div
      style={{
        boxSizing: 'border-box',
        display: 'flex',
        flexDirection: 'column',
        width: 1200,
        height: 630,
        padding: share ? '56px 72px' : '68px 80px',
        background: '#f5f6ff',
        color: INK,
        fontFamily: 'Bricolage Grotesque',
        fontWeight: 800,
        letterSpacing: share ? '-0.03em' : '-0.045em',
      }}
    >
      {share ? (
        <ShareCard {...share} />
      ) : (
        <>
          <Logo size={60} />
          <div style={{ display: 'flex', flexDirection: 'column', fontSize: 94, lineHeight: 1.04, marginTop: 88 }}>
            <div>Stop counting tokens.</div>
            <div style={{ color: BLUE }}>Estimate instead.</div>
          </div>
          <div style={{ fontSize: 38, color: MUTED, marginTop: 62 }}>One UTF-8 scan · 104 bytes per tokenizer</div>
        </>
      )}
    </div>
  );
}
