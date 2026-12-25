import { Download, Github } from 'lucide-react';
import type { Dictionary } from '../i18n/types';
import { SITE } from '../data/site';

interface ClosingCtaProps {
  t: Dictionary;
}

export function ClosingCta({ t }: ClosingCtaProps) {
  return (
    <section className="border-t border-white/[0.06] bg-[#08090a] py-28 lg:py-36">
      <div className="site-container text-center">
        <h2 className="text-display">{t.closingCta.heading}</h2>
        <p className="mx-auto mt-5 max-w-xl text-[17px] leading-[1.55] text-[#8a8f98] sm:text-[19px]">
          {t.closingCta.subheading}
        </p>

        <div className="mt-9 flex flex-col items-center justify-center gap-3 sm:flex-row">
          <a
            href={SITE.releasesUrl}
            target="_blank"
            rel="noreferrer"
            className="inline-flex h-11 w-full items-center justify-center gap-2 rounded-md bg-[#f7f8f8] px-5 text-[14.5px] font-medium tracking-[-0.005em] text-[#08090a] transition-all hover:bg-white/90 active:scale-[0.98] sm:w-auto"
          >
            <Download className="h-4 w-4" />
            <span>{t.closingCta.primaryCta}</span>
          </a>
          <a
            href={SITE.repoUrl}
            target="_blank"
            rel="noreferrer"
            className="inline-flex h-11 w-full items-center justify-center gap-2 rounded-md border border-white/[0.12] bg-transparent px-5 text-[14.5px] font-medium tracking-[-0.005em] text-white transition-all hover:border-white/[0.22] hover:bg-white/[0.04] active:scale-[0.98] sm:w-auto"
          >
            <Github className="h-4 w-4" />
            <span>{t.closingCta.secondaryCta}</span>
          </a>
        </div>
      </div>
    </section>
  );
}
