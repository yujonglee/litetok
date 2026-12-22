export interface SocialCardColors {
  card: string;
  foreground: string;
  'muted-foreground': string;
  primary: string;
}

export function SocialCard(share: boolean, colors: SocialCardColors) {
  return (
    <div
      style={{
        display: 'flex',
        flexDirection: 'column',
        width: 1200,
        height: 630,
        padding: '68px 80px',
        background: colors.card,
        color: colors.foreground,
        fontFamily: 'Bricolage Grotesque',
        fontWeight: 800,
        letterSpacing: '-0.045em',
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: 20, color: colors.primary, fontSize: 60 }}>
        <svg width="60" height="60" viewBox="0 0 32 32" fill={colors.primary}>
          <path
            d="M4 9C9 2 14.5 16 19.5 9M12.5 23C17.5 16 23 30 28 23"
            fill="none"
            stroke={colors.primary}
            strokeWidth="6.5"
            strokeLinecap="round"
          />
          <circle cx="27.5" cy="6.5" r="3.25" />
          <circle cx="4.5" cy="25.5" r="3.25" />
        </svg>
        stopdividingbyfour
      </div>
      {share ? (
        <div style={{ fontSize: 38, color: colors['muted-foreground'], marginTop: 44 }}>Shared token estimate</div>
      ) : (
        <>
          <div style={{ display: 'flex', flexDirection: 'column', fontSize: 94, lineHeight: 1.04, marginTop: 88 }}>
            <div>Stop counting tokens.</div>
            <div style={{ color: colors.primary }}>Estimate instead.</div>
          </div>
          <div style={{ fontSize: 38, color: colors['muted-foreground'], marginTop: 62 }}>
            One UTF-8 scan · 104 bytes per tokenizer
          </div>
        </>
      )}
    </div>
  );
}

export function HeroGlyph(char: string, colors: SocialCardColors) {
  return (
    <div
      style={{
        display: 'flex',
        width: '100%',
        height: '100%',
        justifyContent: 'center',
        alignItems: 'center',
        background: colors.card,
        color: colors.primary,
        fontFamily: 'Bricolage Grotesque',
        fontWeight: 800,
        fontSize: 84,
      }}
    >
      {char}
    </div>
  );
}

export function CaptionGlyph(char: string, colors: SocialCardColors) {
  return (
    <div
      style={{
        display: 'flex',
        width: '100%',
        height: '100%',
        justifyContent: 'center',
        alignItems: 'center',
        background: colors.card,
        color: colors['muted-foreground'],
        fontFamily: 'Bricolage Grotesque',
        fontWeight: 800,
        fontSize: 34,
      }}
    >
      {char}
    </div>
  );
}
