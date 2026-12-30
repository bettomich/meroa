import { useI18n } from "../i18n/I18nProvider";

export interface Provider {
  id: string;
  name: string;
  logo: string;
}

export function ProviderSelector({ items, selected, onSelect }: {
  items: Provider[];
  selected: Provider;
  onSelect: (provider: Provider) => void;
}) {
  const index = items.indexOf(selected);
  return <div className="providers" role="group" aria-label="AI">
    <i style={{ transform: `translateX(${index * 100}%)` }} />
    {items.map((provider, i) => <button key={provider.id} type="button"
      title={provider.name} aria-label={provider.name} aria-pressed={i === index}
      tabIndex={i === index ? 0 : -1}
      onClick={() => onSelect(provider)}
      onKeyDown={event => {
        const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
        if (!step) return;
        event.preventDefault();
        const next = (i + step + items.length) % items.length;
        onSelect(items[next]);
        event.currentTarget.parentElement?.querySelectorAll("button")[next].focus();
      }}>
      <span className={provider.logo} />
    </button>)}
  </div>;
}

interface Quota { label: string; remaining: number }

function Arc({ quota, upper }: { quota: Quota; upper: boolean }) {
  const { t } = useI18n();
  const { remaining, label } = quota;
  const path = "M 18 108 A 102 102 0 0 1 222 108";
  return <>
    <svg viewBox="0 0 240 240" aria-hidden="true" className={upper ? "" : "lower"}>
      <path d={path} stroke="var(--track)" />
      <path d={path} pathLength="100" stroke={remaining <= 10 ? "var(--critical)" : "currentColor"}
        strokeDasharray="100" strokeDashoffset={100 - remaining} opacity={remaining ? 1 : 0}/>
      {Array.from({ length: 11 }, (_, i) =>
        <line key={i} x1="120" x2="120" y1="18" y2={i % 5 ? 22 : 25}
          transform={`rotate(${(i - 5) * 15} 120 108)`} />)}
    </svg>
    <div className={upper ? "reading top" : "reading bottom"}>
      <strong key={remaining} className={remaining <= 10 ? "critical" : ""}>{remaining}%</strong>
      <span>{label}{remaining === 0 && ` · ${t("ui.empty")}`}</span>
    </div>
  </>;
}

export function QuotaDial({ short, long, provider, message }: {
  short?: Quota;
  long?: Quota;
  provider: Provider;
  message?: string;
}) {
  const { t } = useI18n();
  return <section className="dial flow" aria-label={t("ui.remaining")} title={t("ui.remaining")}>
    {short && <Arc upper quota={short} />}
    {long && <Arc upper={false} quota={long} />}
    <div className="axis"><span className={provider.logo} role="img" aria-label={provider.name} title={provider.name} /></div>
    {!short && !long && <p role="status">{message}</p>}
  </section>;
}

export function SyncGrid() {
  return <span aria-hidden="true" className="sync-grid">
    {Array.from({ length: 9 }, (_, i) => <i key={i} style={{ animationDelay: `${i * 65}ms` }} />)}
  </span>;
}
