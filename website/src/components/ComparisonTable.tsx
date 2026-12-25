import { Check, Minus } from 'lucide-react';
import type { Dictionary } from '../i18n/types';

interface ComparisonTableProps {
  t: Dictionary;
}

export function ComparisonTable({ t }: ComparisonTableProps) {
  return (
    <section className="border-t border-white/[0.06] bg-[#08090a] py-24 lg:py-32">
      <div className="site-container">
        <div className="grid gap-6 lg:grid-cols-12 lg:items-end">
          <div className="lg:col-span-6">
            <h2 className="text-heading">{t.comparisonSection.heading}</h2>
          </div>
          <div className="lg:col-span-6">
            <p className="text-[16px] leading-[1.6] text-[#8a8f98] lg:text-right">
              {t.comparisonSection.subheading}
            </p>
          </div>
        </div>

        <div className="mt-10 overflow-hidden rounded-xl border border-white/[0.07] bg-[#0e0f11]">
          <div className="hidden grid-cols-12 border-b border-white/[0.07] bg-[#141517]/70 px-6 py-3.5 text-[12.5px] font-medium text-[#8a8f98] md:grid">
            <div className="col-span-3">{t.comparisonSection.colCapability}</div>
            <div className="col-span-5 text-white">{t.comparisonSection.colAppCycle}</div>
            <div className="col-span-4">{t.comparisonSection.colOthers}</div>
          </div>

          <div className="divide-y divide-white/[0.05]">
            {t.comparisonSection.rows.map((row) => (
              <div
                key={row.capability}
                className="grid gap-3 px-6 py-4 text-[14px] md:grid-cols-12 md:items-center md:gap-4"
              >
                <div className="font-medium text-white md:col-span-3">{row.capability}</div>
                <div className="flex items-start gap-2.5 text-white/90 md:col-span-5">
                  <Check className="mt-0.5 h-4 w-4 shrink-0 text-white" />
                  <span>{row.appcycle}</span>
                </div>
                <div className="flex items-start gap-2.5 text-[#8a8f98] md:col-span-4">
                  <Minus className="mt-0.5 h-4 w-4 shrink-0 text-white/30" />
                  <span>{row.alternatives}</span>
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
}
