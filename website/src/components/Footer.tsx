import type { Dictionary } from '../i18n/types';
import { SITE, assetUrl } from '../data/site';

interface FooterProps {
  t: Dictionary;
}

export function Footer({ t }: FooterProps) {
  return (
    <footer className="border-t border-white/[0.06] bg-[#08090a] py-16">
      <div className="site-container">
        <div className="grid gap-10 md:grid-cols-12">
          <div className="md:col-span-5">
            <a href="#" className="inline-flex items-center gap-2.5 text-white">
              <img
                src={assetUrl('icon.svg')}
                alt="AppCycle"
                width={24}
                height={24}
                className="h-6 w-6 rounded-[6px]"
              />
              <span className="text-[15px] font-semibold tracking-[-0.02em]">{SITE.name}</span>
              <span className="font-mono text-[12px] text-[#8a8f98]">{SITE.version}</span>
            </a>
            <p className="mt-3 max-w-xs text-[13.5px] leading-[1.6] text-[#8a8f98]">
              {t.footer.tagline}
            </p>
          </div>

          <div className="md:col-span-2">
            <h3 className="text-[13px] font-medium text-white">{t.footer.productTitle}</h3>
            <ul className="mt-3.5 space-y-2.5 text-[13.5px] text-[#8a8f98]">
              {t.footer.productLinks.map((link) => (
                <li key={link.label}>
                  <a href={link.href} className="transition-colors hover:text-white">
                    {link.label}
                  </a>
                </li>
              ))}
            </ul>
          </div>

          <div className="md:col-span-2">
            <h3 className="text-[13px] font-medium text-white">{t.footer.resourcesTitle}</h3>
            <ul className="mt-3.5 space-y-2.5 text-[13.5px] text-[#8a8f98]">
              {t.footer.resourceLinks.map((link) => (
                <li key={link.label}>
                  <a
                    href={link.href}
                    target={link.external ? '_blank' : undefined}
                    rel={link.external ? 'noreferrer' : undefined}
                    className="transition-colors hover:text-white"
                  >
                    {link.label}
                  </a>
                </li>
              ))}
            </ul>
          </div>

          <div className="md:col-span-3">
            <h3 className="text-[13px] font-medium text-white">{t.footer.communityTitle}</h3>
            <ul className="mt-3.5 space-y-2.5 text-[13.5px] text-[#8a8f98]">
              {t.footer.communityLinks.map((link) => (
                <li key={link.label}>
                  <a
                    href={link.href}
                    target="_blank"
                    rel="noreferrer"
                    className="transition-colors hover:text-white"
                  >
                    {link.label}
                  </a>
                </li>
              ))}
            </ul>
          </div>
        </div>

        <div className="mt-14 flex flex-col gap-2 border-t border-white/[0.06] pt-6 text-[12.5px] text-[#8a8f98] sm:flex-row sm:items-center sm:justify-between">
          <span>{t.footer.copyright}</span>
          <span className="font-mono text-[12px] text-white/45">{SITE.websiteUrl}</span>
        </div>
      </div>
    </footer>
  );
}
