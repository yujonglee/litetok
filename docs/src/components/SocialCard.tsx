export interface SocialCardShare {
  tokens: string;
  name: string;
  detail: string;
  meta: string;
}

export function SocialCard({ share }: { share?: SocialCardShare }) {
  return (
    <div
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: 1200,
        height: 630,
        padding: '68px 80px',
        background: '#f5f6ff',
        color: '#101224',
        fontFamily: 'Bricolage Grotesque',
        fontWeight: 800,
        letterSpacing: '-0.045em',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: 20, color: '#0117be', fontSize: 60 }}>
        <svg width="60" height="60" viewBox="0 0 32 32" fill="#0117be">
          <path
            d="M4 9C9 2 14.5 16 19.5 9M12.5 23C17.5 16 23 30 28 23"
            fill="none"
            stroke="#0117be"
            strokeWidth="6.5"
            strokeLinecap="round"
          />
          <circle cx="27.5" cy="6.5" r="3.25" />
          <circle cx="4.5" cy="25.5" r="3.25" />
        </svg>
        stopdividingbyfour
      </div>
      {share ? (
        <>
          <div style={{ fontSize: 38, color: '#494f69', marginTop: 44 }}>Shared token estimate</div>
          <div style={{ fontSize: 94, lineHeight: 1.04, letterSpacing: 2, color: '#0117be', marginTop: 32 }}>
            {share.tokens}
          </div>
          <div
            style={{
              display: 'flex',
              flexDirection: 'column',
              gap: 14,
              fontSize: 36,
              color: '#494f69',
              marginTop: 32,
            }}
          >
            <div style={{ display: 'block', lineClamp: 1 }}>{share.name}</div>
            <div>{share.detail}</div>
            <div>{share.meta}</div>
          </div>
        </>
      ) : (
        <>
          <div style={{ display: 'flex', flexDirection: 'column', fontSize: 94, lineHeight: 1.04, marginTop: 88 }}>
            <div>Stop counting tokens.</div>
            <div style={{ color: '#0117be' }}>Estimate instead.</div>
          </div>
          <div style={{ fontSize: 38, color: '#494f69', marginTop: 62 }}>One UTF-8 scan · 104 bytes per tokenizer</div>
        </>
      )}
    </div>
  );
}
