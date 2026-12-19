export const langs = ['ts', 'python', 'rust', 'sh'] as const;
export type Lang = (typeof langs)[number];
