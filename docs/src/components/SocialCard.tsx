export interface SocialCardShare {
  excerpt: string;
  chars: number;
  model: string;
  naive: number;
  estimate: number;
  exact: number;
}

const colors = __SOCIAL_CARD_COLORS__;
const PRIMARY = colors.primary;
const FOREGROUND = colors.foreground;
const MUTED = colors.mutedForeground;
const DESTRUCTIVE = colors.destructive;
const LABEL = { width: 200, fontSize: 32, color: MUTED };

function formatPercent(count: number, reference: number) {
  const percent = Math.round((Math.abs(count - reference) / reference) * 100);
  return `${percent === 0 && count !== reference ? '<1' : percent.toLocaleString('en-US')}%`;
}

function Bar({ value, max, width, color }: { value: number; max: number; width: number; color: string }) {
  if (value === 0) return null;
  return <div style={{ width: Math.max(8, (width * value) / max), height: 68, borderRadius: 8, background: color }} />;
}

function Logo({ size }: { size: number }) {
  return (
    <div style={{ display: 'flex', alignItems: 'center', gap: size / 3, color: PRIMARY, fontSize: size }}>
      <svg width={size} height={size} viewBox="0 0 32 32" fill={PRIMARY}>
        <path
          d="M4 9C9 2 14.5 16 19.5 9M12.5 23C17.5 16 23 30 28 23"
          fill="none"
          stroke={PRIMARY}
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

/** Bars show how far each count is from the exact one. */
function ErrorBars({ naive, estimate, exact }: { naive: number; estimate: number; exact: number }) {
  const rows = [
    { label: 'length ÷ 4', count: naive, prefix: '', color: naive === exact ? MUTED : DESTRUCTIVE },
    { label: 'our estimate', count: estimate, prefix: '~', color: PRIMARY },
  ];
  const max = Math.max(...rows.map(({ count }) => Math.abs(count - exact)));

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 18, marginTop: 'auto' }}>
      {rows.map(({ label, count, prefix, color }) => (
        <div
          key={label}
          style={{ display: 'flex', alignItems: 'center', gap: 20, height: 68, whiteSpace: 'nowrap', color }}
        >
          <div style={LABEL}>{label}</div>
          <Bar value={Math.abs(count - exact)} max={max} width={300} color={color} />
          <div style={{ fontSize: 44 }}>{`${formatPercent(count, exact)} off`}</div>
          <div style={{ display: 'flex', alignItems: 'center', gap: 10, marginLeft: 'auto', fontSize: 40 }}>
            <div>{`${prefix}${count.toLocaleString('en-US')}`}</div>
            <div style={{ fontSize: 26, color: MUTED }}>vs</div>
            <div style={{ color: FOREGROUND }}>{exact.toLocaleString('en-US')}</div>
          </div>
        </div>
      ))}
      <div style={{ alignSelf: 'flex-end', marginTop: -8, fontSize: 24, color: MUTED }}>tokens vs exact</div>
    </div>
  );
}

function ShareCard({ excerpt, chars, model, naive, estimate, exact }: SocialCardShare) {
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
      <ErrorBars naive={naive} estimate={estimate} exact={exact} />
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
        background: colors.card,
        color: FOREGROUND,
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
            <div style={{ color: PRIMARY }}>Estimate instead.</div>
          </div>
          <div style={{ fontSize: 38, color: MUTED, marginTop: 62 }}>One UTF-8 scan · 104 bytes per tokenizer</div>
        </>
      )}
    </div>
  );
}
