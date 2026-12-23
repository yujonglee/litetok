export interface SocialCardShare {
  excerpt: string;
  chars: number;
  model: string;
  naive: number;
  estimate: number;
  /** Null when there is no exact count to compare with. */
  exact: number | null;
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
        <path d="M13.819 1H10.6A1 1 0 0 0 9.893 1.293L1.293 9.893A1 1 0 0 0 1 10.6V21.4A1 1 0 0 0 1.293 22.107L5.411 26.225ZM16.981 1H21.4A1 1 0 0 1 22.107 1.293L30.707 9.893A1 1 0 0 1 31 10.6V21.4A1 1 0 0 1 30.707 22.107L22.107 30.707A1 1 0 0 1 21.4 31H10.6A1 1 0 0 1 9.893 30.707L7.782 28.596ZM17.242 7.82L12.442 18.82A1.7 1.7 0 0 0 14 21.2H19.6V24.5A1.7 1.7 0 0 0 23 24.5V21.2H25A1.7 1.7 0 0 0 25 17.8H23V14.5A1.7 1.7 0 0 0 19.6 14.5V17.8H16.597L20.358 9.18A1.7 1.7 0 0 0 17.242 7.82Z" />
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
      <div style={{ alignSelf: 'flex-end', marginTop: -8, fontSize: 24, color: MUTED }}>estimates vs exact</div>
    </div>
  );
}

/** Bars show the counts themselves. */
function CountBars({ naive, estimate }: { naive: number; estimate: number }) {
  const rows = [
    { label: 'length ÷ 4', count: naive, prefix: '', color: MUTED },
    { label: 'our estimate', count: estimate, prefix: '~', color: PRIMARY },
  ];
  const max = Math.max(...rows.map(({ count }) => count));

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 18, marginTop: 'auto' }}>
      {rows.map(({ label, count, prefix, color }) => (
        <div
          key={label}
          style={{ display: 'flex', alignItems: 'center', gap: 20, height: 68, whiteSpace: 'nowrap', color }}
        >
          <div style={LABEL}>{label}</div>
          <Bar value={count} max={max} width={520} color={color} />
          <div style={{ marginLeft: 'auto', fontSize: 44 }}>{`${prefix}${count.toLocaleString('en-US')}`}</div>
        </div>
      ))}
      <div style={{ alignSelf: 'flex-end', marginTop: -8, fontSize: 24, color: MUTED }}>tokens</div>
    </div>
  );
}

function ShareCard({ excerpt, chars, model, naive, estimate, exact }: SocialCardShare) {
  // Omit the Hub owner only when the checkpoint name already includes it (e.g. nvidia/NVIDIA-…).
  const [owner, repo] = model.split('/');
  const modelName = owner && repo?.toLowerCase().startsWith(owner.toLowerCase()) ? repo : model;
  const longModel = modelName.length > 26;
  const largeText = excerpt.length <= 40;

  return (
    <>
      <div
        style={{ display: 'flex', flexWrap: 'wrap', justifyContent: 'space-between', alignItems: 'center', gap: 26 }}
      >
        <Logo size={40} />
        <div
          style={{
            display: 'block',
            lineClamp: 1,
            maxWidth: '100%',
            fontSize: longModel ? 34 : 38,
            letterSpacing: '-0.01em',
          }}
        >
          {modelName}
        </div>
      </div>
      <div style={{ display: 'flex', gap: 20, marginTop: 48 }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 4, width: 200, paddingTop: 6, color: MUTED }}>
          <div style={{ fontSize: 32 }}>input</div>
          <div style={{ fontSize: 24 }}>{`${chars.toLocaleString('en-US')} ${chars === 1 ? 'char' : 'chars'}`}</div>
        </div>
        <div
          style={{
            display: 'block',
            lineClamp: longModel || largeText ? 2 : 3,
            wordBreak: 'break-word',
            width: 836,
            fontSize: largeText ? 52 : 38,
            fontWeight: 600,
            letterSpacing: '-0.01em',
            lineHeight: 1.35,
          }}
        >
          {excerpt}
        </div>
      </div>
      {exact === null ? (
        <CountBars naive={naive} estimate={estimate} />
      ) : (
        <ErrorBars naive={naive} estimate={estimate} exact={exact} />
      )}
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
          <div style={{ fontSize: 38, color: MUTED, marginTop: 62 }}>One UTF-8 scan · 92 bytes per tokenizer</div>
        </>
      )}
    </div>
  );
}
