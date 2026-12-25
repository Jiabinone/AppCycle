import { useState } from 'react';
import { Maximize2 } from 'lucide-react';
import type { Dictionary } from '../i18n/types';
import { assetUrl } from '../data/site';

interface RuntimeTheaterProps {
  t: Dictionary;
  onZoomImage: (src: string, alt: string) => void;
}

export function RuntimeTheater({ t, onZoomImage }: RuntimeTheaterProps) {
  const [activeId, setActiveId] = useState(t.runtimeTheater.steps[0].id);
  const current =
    t.runtimeTheater.steps.find((step) => step.id === activeId) ?? t.runtimeTheater.steps[0];
  const imgSrc = assetUrl(current.image);

  return (
    <section id="runtime" className="border-t border-white/[0.06] bg-[#08090a] py-24 lg:py-32">
      <div className="site-container">
        <div className="grid gap-12 lg:grid-cols-12 lg:items-center lg:gap-14">
          {/* Left: Orca Bots-style interactive state switcher */}
          <div className="lg:col-span-5">
            <h2 className="text-heading">{t.runtimeTheater.heading}</h2>
            <p className="mt-5 text-[16px] leading-[1.65] text-white/70">
              {t.runtimeTheater.subheading}
            </p>

            <div className="mt-8 space-y-2" role="tablist" aria-label={t.runtimeTheater.heading}>
              {t.runtimeTheater.steps.map((step) => {
                const active = step.id === current.id;
                return (
                  <button
                    key={step.id}
                    type="button"
                    role="tab"
                    aria-selected={active}
                    onClick={() => setActiveId(step.id)}
                    className={`block w-full rounded-xl p-4 text-left transition-colors ${
                      active
                        ? 'bg-white/[0.07] text-white'
                        : 'bg-transparent text-white/60 hover:bg-white/[0.03] hover:text-white/85'
                    }`}
                  >
                    <div className="text-[15px] font-medium tracking-[-0.01em] text-white">
                      {step.title}
                    </div>
                    <p
                      className={`mt-1.5 text-[13.5px] leading-[1.6] ${
                        active ? 'text-[#a1a7b0]' : 'text-[#737882]'
                      }`}
                    >
                      {step.description}
                    </p>
                  </button>
                );
              })}
            </div>

            <div className="mt-6 pl-1">
              <a
                href="#cli"
                className="text-[13.5px] font-medium text-white/75 transition-colors hover:text-white"
              >
                {t.runtimeTheater.ctaLabel}
              </a>
            </div>
          </div>

          {/* Right: Large, uncropped high-contrast window frame */}
          <div className="lg:col-span-7">
            <div className="window-elevation group relative overflow-hidden rounded-xl bg-[#0e0f11]">
              <button
                type="button"
                onClick={() => onZoomImage(imgSrc, current.alt)}
                className="block w-full overflow-hidden text-left"
                aria-label={t.hero.zoomHint}
              >
                <img
                  key={current.image}
                  src={imgSrc}
                  alt={current.alt}
                  width={2000}
                  height={1288}
                  className="block w-full transition-transform duration-500 ease-out group-hover:scale-[1.012]"
                />
              </button>

              <div className="flex items-center justify-between border-t border-white/[0.07] bg-[#0c0d10] px-4 py-2.5">
                <span className="font-mono text-[12px] text-[#8a8f98]">{current.meta}</span>
                <button
                  type="button"
                  onClick={() => onZoomImage(imgSrc, current.alt)}
                  className="inline-flex items-center gap-1.5 text-[12px] font-medium text-white/70 transition-colors hover:text-white"
                >
                  <Maximize2 className="h-3.5 w-3.5" />
                  <span>{t.hero.zoomHint}</span>
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
