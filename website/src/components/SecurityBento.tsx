import type { Dictionary } from '../i18n/types';

interface SecurityBentoProps {
  t: Dictionary;
}

export function SecurityBento({ t }: SecurityBentoProps) {
  return (
    <section id="security" className="border-t border-white/[0.06] bg-[#08090a] py-24 lg:py-32">
      <div className="site-container">
        <div className="max-w-2xl">
          <h2 className="text-heading">{t.bentoSection.heading}</h2>
          <p className="mt-4 text-[16px] leading-[1.6] text-[#8a8f98]">
            {t.bentoSection.subheading}
          </p>
        </div>

        <div className="mt-12 grid gap-4 md:grid-cols-2 lg:grid-cols-3">
          {t.bentoSection.cards.map((card, index) => {
            const isInverted = index === 0;
            return (
              <article
                key={card.id}
                className={`flex flex-col justify-between rounded-xl p-6 transition-colors ${
                  isInverted
                    ? 'bg-[#f7f8f8] text-[#08090a]'
                    : 'border border-white/[0.07] bg-[#0e0f11] text-white hover:border-white/[0.15]'
                }`}
              >
                <div>
                  {card.metric && (
                    <div
                      className={`inline-flex rounded-md px-2 py-0.5 font-mono text-[11.5px] font-medium ${
                        isInverted
                          ? 'bg-[#08090a]/10 text-[#08090a]'
                          : 'border border-white/[0.08] bg-white/[0.03] text-white/75'
                      }`}
                    >
                      {card.metric}
                    </div>
                  )}
                  <h3
                    className={`mt-4 text-[16px] font-medium tracking-[-0.01em] ${
                      isInverted ? 'text-[#08090a]' : 'text-white'
                    }`}
                  >
                    {card.title}
                  </h3>
                  <p
                    className={`mt-2.5 text-[14px] leading-[1.6] ${
                      isInverted ? 'text-[#08090a]/75' : 'text-[#8a8f98]'
                    }`}
                  >
                    {card.description}
                  </p>
                </div>

                {isInverted && (
                  <div className="mt-6">
                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-[#08090a]/12">
                      <div className="h-full w-[93%] rounded-full bg-[#08090a]" />
                    </div>
                    <div className="mt-2 flex justify-between font-mono text-[11px] text-[#08090a]/65">
                      <span>AppCycle.app ~7.0 MB</span>
                      <span>CI Gate &lt;= 7.5 MB</span>
                    </div>
                  </div>
                )}
              </article>
            );
          })}
        </div>
      </div>
    </section>
  );
}
