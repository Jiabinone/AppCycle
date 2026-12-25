import { useState } from 'react';
import { Check, Copy, Download, Github, Maximize2 } from 'lucide-react';
import type { Dictionary, HeroTabId } from '../i18n/types';
import { SITE, assetUrl } from '../data/site';

interface HeroProps {
  t: Dictionary;
  onZoomImage: (src: string, alt: string) => void;
}

export function Hero({ t, onZoomImage }: HeroProps) {
  const [activeTab, setActiveTab] = useState<HeroTabId>('apps');
  const [copied, setCopied] = useState(false);

  const currentTab = t.hero.tabs.find((item) => item.id === activeTab) ?? t.hero.tabs[0];
  const currentImg = assetUrl(currentTab.image);
  const popoverImg = assetUrl('screenshots/tray-popover.jpg');

  const handleCopyBrew = async () => {
    try {
      await navigator.clipboard.writeText(SITE.commands.homebrewOneLine);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2200);
    } catch {
      // Ignore clipboard rejection
    }
  };

  return (
    <section className="relative overflow-hidden bg-[#08090a] pb-16 pt-28 sm:pt-36 lg:pb-24">
      <div className="site-container">
        {/* Centered minimalist hero copy */}
        <div className="mx-auto max-w-4xl text-center">
          <div className="rise-1 inline-flex items-center gap-2 text-[13px] font-medium text-white/60">
            <span>{t.hero.eyebrowPrefix}</span>
            <span className="inline-flex items-center rounded-[4px] bg-[#f97316] px-1.5 py-0.5 font-mono text-[11px] font-semibold leading-none text-[#08090a]">
              {t.hero.eyebrowBadge}
            </span>
            <span>{t.hero.eyebrowSuffix}</span>
          </div>

          <h1 className="text-display rise-1 mt-5">{t.hero.headline}</h1>

          <p className="rise-2 mx-auto mt-6 max-w-2xl text-[17px] leading-[1.5] tracking-[-0.01em] text-[#8a8f98] sm:text-[20px]">
            {t.hero.subheadlineLead}
            <a
              href="#runtime"
              className="text-white underline decoration-white/30 underline-offset-4 transition-colors hover:decoration-white"
            >
              {t.hero.subheadlineLink}
            </a>
            {t.hero.subheadlineTail}
          </p>

          {/* High-contrast monochrome dual CTA */}
          <div className="rise-2 mt-9 flex flex-col items-center justify-center gap-3 sm:flex-row">
            <a
              href={SITE.releasesUrl}
              target="_blank"
              rel="noreferrer"
              className="inline-flex h-11 w-full items-center justify-center gap-2 rounded-md bg-[#f7f8f8] px-5 text-[14.5px] font-medium tracking-[-0.005em] text-[#08090a] transition-all hover:bg-white/90 active:scale-[0.98] sm:w-auto"
            >
              <Download className="h-4 w-4" />
              <span>{t.hero.primaryCta}</span>
            </a>

            <a
              href={SITE.repoUrl}
              target="_blank"
              rel="noreferrer"
              className="inline-flex h-11 w-full items-center justify-center gap-2 rounded-md border border-white/[0.12] bg-transparent px-5 text-[14.5px] font-medium tracking-[-0.005em] text-white transition-all hover:border-white/[0.22] hover:bg-white/[0.04] active:scale-[0.98] sm:w-auto"
            >
              <Github className="h-4 w-4" />
              <span>{t.hero.secondaryCta}</span>
            </a>
          </div>

          {/* Subtle secondary brew command line */}
          <div className="rise-2 mt-4 flex justify-center">
            <button
              type="button"
              onClick={handleCopyBrew}
              className="inline-flex items-center gap-2 rounded-md px-2.5 py-1 text-[12.5px] text-[#8a8f98] transition-colors hover:text-white"
            >
              <span className="font-mono">{copied ? t.hero.copied : t.hero.brewHint}</span>
              {copied ? (
                <Check className="h-3.5 w-3.5 text-[#22c55e]" />
              ) : (
                <Copy className="h-3.5 w-3.5 opacity-70" />
              )}
            </button>
          </div>
        </div>

        {/* Orca-style centered capsule tablist */}
        <div className="rise-3 mt-12 flex justify-center">
          <div
            role="tablist"
            aria-label="AppCycle workspaces"
            className="hairline-inset subtle-scroll inline-flex max-w-full items-center gap-1 overflow-x-auto rounded-lg border border-white/[0.07] bg-white/[0.025] p-1"
          >
            {t.hero.tabs.map((tab) => {
              const active = tab.id === currentTab.id;
              return (
                <button
                  key={tab.id}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => setActiveTab(tab.id)}
                  className={`relative shrink-0 rounded-md px-3.5 py-2 text-[13px] font-medium tracking-[-0.005em] transition-colors ${
                    active
                      ? 'bg-white/[0.08] text-white'
                      : 'text-white/55 hover:text-white/85'
                  }`}
                >
                  <span>{tab.label}</span>
                  {active && (
                    <span
                      aria-hidden="true"
                      className="absolute inset-x-2.5 bottom-0 h-[1.5px] rounded-full bg-white/90"
                    />
                  )}
                </button>
              );
            })}
          </div>
        </div>

        {/* Primary native macOS window frame + peeking menu bar companion popover */}
        <div className="rise-3 relative mt-6 lg:pr-16">
          <div className="window-elevation group relative overflow-hidden rounded-xl bg-[#030303]/90">
            <button
              type="button"
              onClick={() => onZoomImage(currentImg, currentTab.alt)}
              className="block w-full overflow-hidden text-left"
              aria-label={t.hero.zoomHint}
            >
              <img
                key={currentTab.image}
                src={currentImg}
                alt={currentTab.alt}
                width={2000}
                height={1288}
                className="block w-full transition-transform duration-500 ease-out group-hover:scale-[1.008]"
              />
            </button>

            <button
              type="button"
              onClick={() => onZoomImage(currentImg, currentTab.alt)}
              aria-label={t.hero.zoomHint}
              className="absolute bottom-4 left-4 inline-flex h-8 items-center gap-1.5 rounded-md border border-white/[0.12] bg-[#08090a]/85 px-3 text-[12px] font-medium text-white/85 opacity-0 backdrop-blur-md transition-opacity hover:text-white group-hover:opacity-100 focus-visible:opacity-100"
            >
              <Maximize2 className="h-3.5 w-3.5" />
              <span>{t.hero.zoomHint}</span>
            </button>
          </div>

          {/* Peeking Menu Bar Companion Popover on desktop (mirrors Orca companion frame) */}
          <button
            type="button"
            onClick={() => onZoomImage(popoverImg, t.hero.popoverAlt)}
            aria-label={t.hero.popoverAlt}
            className="popover-elevation group/pop absolute -bottom-5 right-0 hidden w-[238px] overflow-hidden rounded-xl bg-[#0c0d10] transition-transform duration-300 hover:-translate-y-1 lg:block xl:w-[260px]"
          >
            <img
              src={popoverImg}
              alt={t.hero.popoverAlt}
              width={728}
              height={1096}
              className="block w-full"
            />
          </button>
        </div>

        {/* Tech primitives trust strip */}
        <div className="mt-20 border-t border-white/[0.06] pt-10 text-center">
          <p className="text-[12.5px] font-medium tracking-[-0.005em] text-[#8a8f98]">
            {t.techStrip.label}
          </p>
          <div className="mt-5 flex flex-wrap items-center justify-center gap-x-8 gap-y-3">
            {t.techStrip.items.map((item) => (
              <span
                key={item}
                className="font-mono text-[13px] font-medium tracking-[-0.01em] text-white/45 transition-colors hover:text-white/80"
              >
                {item}
              </span>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
}
