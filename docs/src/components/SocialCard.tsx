export function SocialCard(share: boolean) {
  return (
    <div
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: 1200,
        height: 630,
        padding: '68px 80px',
        background: '#edf5ff',
        color: '#161616',
        fontFamily: 'Bricolage Grotesque',
        fontWeight: 800,
        letterSpacing: '-0.045em',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: 20, color: '#0f62fe', fontSize: 60 }}>
        <svg width="60" height="60" viewBox="0 0 32 32" fill="#0f62fe">
          <path
            d="M4 9C9 2 14.5 16 19.5 9M12.5 23C17.5 16 23 30 28 23"
            fill="none"
            stroke="#0f62fe"
            strokeWidth="6.5"
            strokeLinecap="round"
          />
          <circle cx="27.5" cy="6.5" r="3.25" />
          <circle cx="4.5" cy="25.5" r="3.25" />
        </svg>
        stopdividingbyfour
      </div>
      {share ? (
        <div style={{ fontSize: 38, color: '#525252', marginTop: 44 }}>Shared token estimate</div>
      ) : (
        <>
          <div style={{ display: 'flex', flexDirection: 'column', fontSize: 94, lineHeight: 1.04, marginTop: 88 }}>
            <div>Stop counting tokens.</div>
            <div style={{ color: '#0f62fe' }}>Estimate instead.</div>
          </div>
          <div style={{ fontSize: 38, color: '#525252', marginTop: 62 }}>One UTF-8 scan · 104 bytes per tokenizer</div>
        </>
      )}
    </div>
  );
}

export function HeroGlyph(char: string) {
  return (
    <div
      style={{
        display: 'flex',
        width: '100%',
        height: '100%',
        justifyContent: 'center',
        alignItems: 'center',
        background: '#edf5ff',
        color: '#0f62fe',
        fontFamily: 'Bricolage Grotesque',
        fontWeight: 800,
        fontSize: 84,
      }}
    >
      {char}
    </div>
  );
}

export function CaptionGlyph(char: string) {
  return (
    <div
      style={{
        display: 'flex',
        width: '100%',
        height: '100%',
        justifyContent: 'center',
        alignItems: 'center',
        background: '#edf5ff',
        color: '#525252',
        fontFamily: 'Bricolage Grotesque',
        fontWeight: 800,
        fontSize: 34,
      }}
    >
      {char}
    </div>
  );
}
