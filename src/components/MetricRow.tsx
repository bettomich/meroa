import { type CSSProperties } from "react";
import { type IconName } from "./Icon";
import { MetricIcon } from "./MetricIcon";

interface MetricRowProps {
  icon: IconName;
  label: string;
  value: string;
  selected: boolean;
  onSelect: () => void;
}

function MetricValue({ value, credits }: { value: string; credits: boolean }) {
  const isPercentage = value.endsWith("%");
  // Only plain integers can be represented exactly by a CSS counter.
  const count = credits && /^(0|[1-9]\d{0,6})$/.test(value);
  const number = isPercentage ? value.slice(0, -1) : value;

  return (
    <span className="metric-row__value">
      {count ? <span className="credit-count" style={{ "--balance": Number(value) } as CSSProperties}>
        <span>{number}</span><span aria-hidden="true" />
      </span> : <span className="metric-row__value-number">{number}</span>}
      {isPercentage ? <span className="metric-row__value-unit">%</span> : null}
    </span>
  );
}

export function MetricRow({ icon, label, value, selected, onSelect }: MetricRowProps) {
  return (
    <button
      className={selected ? "metric-row is-selected" : "metric-row"}
      type="button"
      aria-pressed={selected}
      onClick={onSelect}
    >
      <MetricIcon name={icon} />
      <span className="metric-row__label">{label}</span>
      <MetricValue value={value} credits={icon === "cursor"} />
    </button>
  );
}
