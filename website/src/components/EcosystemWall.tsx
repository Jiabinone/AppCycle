import type { Dictionary } from '../i18n/types';

interface EcosystemWallProps {
  t: Dictionary;
}

export function EcosystemWall({ t }: EcosystemWallProps) {
  return (
    <section className="border-t border-white/[0.06] bg-[#08090a] py-24 lg:py-32">
      <div className="site-container">
        <div className="mx-auto max-w-2xl text-center">
          <h2 className="text-heading">{t.ecosystemSection.heading}</h2>
          <p className="mt-4 text-[16px] leading-[1.6] text-[#8a8f98]">
            {t.ecosystemSection.subheading}
          </p>
        </div>

        <div className="mx-auto mt-12 flex max-w-4xl flex-wrap items-center justify-center gap-2.5">
          {t.ecosystemSection.pills.map((pill) => (
            <div
              key={pill.name}
              className="inline-flex items-center gap-2 rounded-lg border border-white/[0.07] bg-[#0e0f11] px-3.5 py-2.5 text-[13.5px] transition-colors hover:border-white/[0.16] hover:bg-[#141517]"
            >
              <span className="font-medium text-white">{pill.name}</span>
              <span className="font-mono text-[11px] text-[#8a8f98]">{pill.tag}</span>
            </div>
          ))}

          <div className="inline-flex items-center rounded-lg border border-dashed border-white/[0.16] bg-transparent px-4 py-2.5 text-[13.5px] font-medium text-white/65">
            {t.ecosystemSection.wildcard}
          </div>
        </div>
      </div>
    </section>
  );
}
