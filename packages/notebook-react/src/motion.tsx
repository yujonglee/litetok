import { domMax, LazyMotion, MotionConfig } from 'motion/react';
import type { ReactNode } from 'react';

export const snappySpring = { type: 'spring', visualDuration: 0.25, bounce: 0.15 } as const;
export const quickFade = { duration: 0.18, ease: [0.22, 1, 0.36, 1] } as const;

export function MotionProvider({ children }: { children: ReactNode }) {
  return (
    <LazyMotion features={domMax} strict>
      <MotionConfig reducedMotion="user">{children}</MotionConfig>
    </LazyMotion>
  );
}
