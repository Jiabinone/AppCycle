import { useEffect, useState } from 'react';
import { Download, Github, Languages, Menu, X } from 'lucide-react';
import type { Dictionary, Locale } from '../i18n/types';
import { SITE, assetUrl } from '../data/site';

interface NavbarProps {
  t: Dictionary;
  locale: Locale;
  onToggleLocale: () => void;
}

export function Navbar({ t, locale, onToggleLocale }: NavbarProps) {
  const [mobileOpen, setMobileOpen] = useState(false);
  const [scrolled, setScrolled] = useState(false);

  useEffect(() => {
    const onScroll = () => setScrolled(window.scrollY > 12);
    onScroll();
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => window.removeEventListener('scroll', onScroll);
  }, []);

  const navItems = [
    { href: '#features', label: t.nav.features },
    { href: '#runtime', label: t.nav.runtime },
    { href: '#cli', label: t.nav.cli },
    { href: '#install', label: t.nav.install },
    { href: '#faq', label: t.nav.faq },
  ];

  return (
    <header className="fixed inset-x-0 top-0 z-50 h-16">
      <div
        aria-hidden="true"
        className={`pointer-events-none absolute inset-0 transition-all duration-300 ${
          scrolled || mobileOpen
            ? 'border-b border-white/[0.06] bg-[#08090a]/80 backdrop-blur-xl'
            : 'border-b border-transparent bg-transparent'
        }`}
      />

      <div className="site-container relative flex h-16 items-center justify-between">
        <div className="flex items-center gap-8">
          <a
            href="#"
            className="flex items-center gap-2.5 text-white transition-opacity hover:opacity-90"
          >
            <img
              src={assetUrl('icon.svg')}
              alt="AppCycle"
              width={24}
              height={24}
              className="h-6 w-6 rounded-[6px]"
            />
            <span className="text-[15px] font-semibold tracking-[-0.02em] text-white">
              {SITE.name}
            </span>
          </a>

          <nav aria-label="Primary" className="hidden items-center gap-6 md:flex">
            {navItems.map((item) => (
              <a
                key={item.href}
                href={item.href}
                className="text-[13.5px] font-medium tracking-[-0.005em] text-white/65 transition-colors hover:text-white"
              >
                {item.label}
              </a>
            ))}
          </nav>
        </div>

        <div className="hidden items-center gap-2.5 md:flex">
          <a
            href={SITE.repoUrl}
            target="_blank"
            rel="noreferrer"
            className="inline-flex h-8 items-center gap-1.5 rounded-md px-2.5 text-[13px] font-medium text-white/70 transition-colors hover:text-white"
          >
            <Github className="h-4 w-4" />
            <span className="font-mono text-[12px]">{SITE.version}</span>
          </a>

          <button
            type="button"
            onClick={onToggleLocale}
            aria-label={t.nav.toggleLangLabel}
            className="shimmer-pill inline-flex h-8 items-center gap-1.5 rounded-md px-3 text-[13px] font-medium text-white/85 transition-colors hover:text-white active:scale-[0.98]"
          >
            <Languages className="h-3.5 w-3.5 text-white/70" />
            <span>{locale === 'zh' ? 'English' : '中文'}</span>
          </button>

          <a
            href={SITE.releasesUrl}
            target="_blank"
            rel="noreferrer"
            className="inline-flex h-8 items-center gap-1.5 rounded-md bg-[#f7f8f8] px-3.5 text-[13.5px] font-medium tracking-[-0.005em] text-[#08090a] transition-all hover:bg-white/90 active:scale-[0.98]"
          >
            <Download className="h-3.5 w-3.5" />
            <span>{t.nav.download}</span>
          </a>
        </div>

        <div className="flex items-center gap-2 md:hidden">
          <button
            type="button"
            onClick={onToggleLocale}
            aria-label={t.nav.toggleLangLabel}
            className="inline-flex h-9 items-center gap-1 rounded-md border border-white/[0.12] bg-white/[0.03] px-2.5 text-[13px] font-medium text-white/90"
          >
            <Languages className="h-3.5 w-3.5 text-white/70" />
            <span>{locale === 'zh' ? 'EN' : '中文'}</span>
          </button>
          <button
            type="button"
            onClick={() => setMobileOpen((prev) => !prev)}
            aria-expanded={mobileOpen}
            aria-label={mobileOpen ? 'Close menu' : 'Open menu'}
            className="inline-flex h-9 w-9 items-center justify-center rounded-md border border-white/[0.12] bg-white/[0.03] text-white"
          >
            {mobileOpen ? <X className="h-4 w-4" /> : <Menu className="h-4 w-4" />}
          </button>
        </div>
      </div>

      {mobileOpen && (
        <div className="relative border-b border-white/[0.07] bg-[#08090a]/95 px-6 pb-5 pt-2 backdrop-blur-xl md:hidden">
          <nav className="flex flex-col">
            {navItems.map((item) => (
              <a
                key={item.href}
                href={item.href}
                onClick={() => setMobileOpen(false)}
                className="flex min-h-[44px] items-center border-b border-white/[0.05] text-[14.5px] font-medium text-white/75 hover:text-white"
              >
                {item.label}
              </a>
            ))}
          </nav>
          <div className="mt-4 flex flex-col gap-2.5">
            <a
              href={SITE.releasesUrl}
              target="_blank"
              rel="noreferrer"
              className="inline-flex min-h-[44px] items-center justify-center gap-2 rounded-md bg-[#f7f8f8] px-4 text-[14px] font-medium text-[#08090a]"
            >
              <Download className="h-4 w-4" />
              <span>{t.hero.primaryCta}</span>
            </a>
            <a
              href={SITE.repoUrl}
              target="_blank"
              rel="noreferrer"
              className="inline-flex min-h-[44px] items-center justify-center gap-2 rounded-md border border-white/[0.12] px-4 text-[14px] font-medium text-white"
            >
              <Github className="h-4 w-4" />
              <span>{t.hero.secondaryCta}</span>
            </a>
          </div>
        </div>
      )}
    </header>
  );
}
