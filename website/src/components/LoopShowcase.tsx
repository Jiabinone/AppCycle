import { useState } from 'react';
import { Check, Maximize2 } from 'lucide-react';
import type { Dictionary } from '../i18n/types';
import { assetUrl } from '../data/site';

interface LoopShowcaseProps {
  t: Dictionary;
  onZoomImage: (src: string, alt: string) => void;
}

export function LoopShowcase({ t, onZoomImage }: LoopShowcaseProps) {
  const [activeId, setActiveId] = useState(t.loopSection.tabs[0].id);
  const current =
    t.loopSection.tabs.find((item) => item.id === activeId) ?? t.loopSection.tabs[0];
  const imgSrc = assetUrl(current.image);

  return (
    <section id="features" className="border-t border-white/[0.06] bg-[#08090a] py-24 lg:py-32">
      <div className="site-container">
        <div className="mx-auto max-w-2xl text-center">
          <h2 className="text-heading">{t.loopSection.heading}</h2>
          <p className="mt-4 text-[16px] leading-[1.6] text-[#8a8f98]">
            {t.loopSection.subheading}
          </p>
        </div>

        {/* Centered minimalist pill selector */}
        <div className="mt-10 flex justify-center">
          <div
            role="tablist"
            aria-label={t.loopSection.heading}
            className="subtle-scroll inline-flex max-w-full flex-wrap justify-center gap-2"
          >
            {t.loopSection.tabs.map((item) => {
              const active = item.id === current.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => setActiveId(item.id)}
                  className={`min-h-[36px] rounded-full border px-4 text-[13.5px] font-medium tracking-[-0.005em] transition-all ${
                    active
                      ? 'border-white/[0.18] bg-white/[0.1] text-white'
                      : 'border-white/[0.07] bg-[#0e0f11] text-[#8a8f98] hover:border-white/[0.14] hover:text-white'
                  }`}
                >
                  {item.label}
                </button>
              );
            })}
          </div>
        </div>

        {/* Split left copy / right crisp product window */}
        <div className="mt-12 grid gap-10 lg:grid-cols-12 lg:items-center">
          <div className="lg:col-span-5">
            <h3 className="text-[26px] font-medium leading-[1.18] tracking-[-0.02em] text-white sm:text-[28px]">
              {current.title}
            </h3>
            <p className="mt-4 text-[15px] leading-[1.65] text-[#8a8f98]">
              {current.description}
            </p>
            <ul className="mt-6 space-y-3">
              {current.bullets.map((bullet) => (
                <li key={bullet} className="flex items-start gap-2.5 text-[14px] leading-[1.6] text-white/80">
                  <Check className="mt-1 h-4 w-4 shrink-0 text-white/75" />
                  <span>{bullet}</span>
                </li>
              ))}
            </ul>
          </div>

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
              <button
                type="button"
                onClick={() => onZoomImage(imgSrc, current.alt)}
                aria-label={t.hero.zoomHint}
                className="absolute bottom-3.5 right-3.5 inline-flex h-8 items-center gap-1.5 rounded-md border border-white/[0.12] bg-[#08090a]/85 px-3 text-[12px] font-medium text-white/85 opacity-0 backdrop-blur-md transition-opacity group-hover:opacity-100 focus-visible:opacity-100"
              >
                <Maximize2 className="h-3.5 w-3.5" />
                <span>{t.hero.zoomHint}</span>
              </button>
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}
