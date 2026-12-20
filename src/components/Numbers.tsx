import { useEffect, useRef, useState } from "react";
import NumberFlow from "@number-flow/react";
import { locale } from "../lib/appearance";
import { bytesParts } from "../lib/format";

/** Holds a fast-changing value and releases it at most every `ms`, so rolling digits stay readable. */
export function useThrottled<T>(value: T, ms: number): T {
  const [v, setV] = useState(value);
  const last = useRef(0);
  const pending = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => {
    const now = performance.now();
    const wait = ms - (now - last.current);
    if (wait <= 0) {
      last.current = now;
      setV(value);
    } else {
      if (pending.current) clearTimeout(pending.current);
      pending.current = setTimeout(() => {
        last.current = performance.now();
        setV(value);
      }, wait);
    }
    return () => {
      if (pending.current) clearTimeout(pending.current);
    };
  }, [value, ms]);
  return v;
}

const timing = {
  transformTiming: { duration: 420, easing: "cubic-bezier(0.2, 0, 0, 1)" },
  spinTiming: { duration: 420, easing: "cubic-bezier(0.2, 0, 0, 1)" },
  opacityTiming: { duration: 200, easing: "ease-out" },
};

/** Odometer-style byte value ("35.2 MB"), with the number rolling and the unit static. */
export function Bytes({ bytes, perSecond = false, throttle = 500, className = "" }: { bytes: number; perSecond?: boolean; throttle?: number; className?: string }) {
  const v = useThrottled(bytes, throttle);
  const { value, unit, digits } = bytesParts(v);
  return (
    <span className={`num ${className}`}>
      <NumberFlow
        locales={locale()}
        value={value}
        format={{ minimumFractionDigits: digits, maximumFractionDigits: digits }}
        {...timing}
        willChange
      />
      <span className="num__unit">
        {" "}
        {unit}
        {perSecond ? "/s" : ""}
      </span>
    </span>
  );
}

export function Percent({ value, className = "" }: { value: number; className?: string }) {
  const v = useThrottled(Math.floor(value), 250);
  return (
    <span className={`num ${className}`}>
      <NumberFlow locales={locale()} value={v} suffix="%" {...timing} />
    </span>
  );
}
