import { useId } from "react";

import { dashes, gaugeDashes, litCells, wavePath } from "./coreGeometry";
import "./core.css";

/** Ce que fait NEXUS, montré par le noyau (ADR-0021). */
export type CoreState =
  "idle" | "listening" | "thinking" | "replying" | "speaking" | "confirming" | "stopped";

/** États où l'onde entoure le cœur : des mots passent, dans un sens ou dans l'autre. */
const WAVING: readonly CoreState[] = ["listening", "replying", "speaking"];

interface NexusCoreProps {
  readonly state: CoreState;
  /** Part allumée de la jauge, de 0 à 1 ; sans elle, l'anneau reste éteint. */
  readonly gauge?: number | undefined;
  readonly label?: string;
  readonly caption?: string;
  readonly className?: string;
}

interface Ring {
  readonly radius: number;
  readonly width: number;
  readonly opacity: number;
  readonly arcs?: readonly number[];
  readonly spin?: "forward" | "backward";
}

const TICKS: readonly Ring[] = [
  { radius: 292, width: 1, opacity: 0.3 },
  { radius: 281, width: 9, opacity: 0.45, arcs: [0.4, 2.6] },
  { radius: 278, width: 15, opacity: 0.9, arcs: [0.7, 29.3] },
];

const WHOLE_RINGS: readonly Ring[] = [
  {
    radius: 252,
    width: 11,
    opacity: 0.5,
    arcs: [62, 7, 24, 5, 96, 9, 40, 7, 14, 96],
    spin: "forward",
  },
  { radius: 252, width: 11, opacity: 0.95, arcs: [34, 326], spin: "forward" },
  { radius: 237, width: 1, opacity: 0.5 },
  {
    radius: 187,
    width: 2.5,
    opacity: 0.9,
    arcs: [118, 12, 46, 20, 8, 20, 90, 46],
    spin: "backward",
  },
  { radius: 178, width: 1, opacity: 0.35 },
];

/** Anneaux brisés de l'arrêt d'urgence. */
const BROKEN_RINGS: readonly Ring[] = [
  { radius: 250, width: 12, opacity: 0.85, arcs: [52, 20, 8, 34, 70, 14, 30, 132] },
  { radius: 186, width: 3, opacity: 0.8, arcs: [80, 44, 20, 60, 96, 60] },
];

const GAUGE_RADIUS = 214;
const GAUGE_WIDTH = 24;
const COIL_RADIUS = 110;
const COILS = [27, 9] as const;

function RingShape({ ring }: { readonly ring: Ring }) {
  return (
    <circle
      className={ring.spin === undefined ? undefined : `core__spin core__spin--${ring.spin}`}
      r={ring.radius}
      strokeWidth={ring.width}
      strokeOpacity={ring.opacity}
      strokeDasharray={ring.arcs === undefined ? undefined : dashes(ring.radius, ring.arcs)}
    />
  );
}

function Gauge({ fraction }: { readonly fraction: number | undefined }) {
  const lit = litCells(fraction ?? 0);
  return (
    <>
      <circle
        r={GAUGE_RADIUS}
        strokeWidth={GAUGE_WIDTH}
        strokeOpacity={0.22}
        strokeDasharray={dashes(GAUGE_RADIUS, [1.9, 1.1])}
      />
      {lit === 0 ? null : (
        <circle
          className="core__gauge"
          r={GAUGE_RADIUS}
          strokeWidth={GAUGE_WIDTH}
          strokeDasharray={gaugeDashes(GAUGE_RADIUS, lit)}
          transform="rotate(-90)"
        />
      )}
    </>
  );
}

function Heart({ waving }: { readonly waving: boolean }) {
  return (
    <>
      {waving ? (
        <path className="core__wave" d={wavePath(136, 150, 58)} strokeWidth={3} />
      ) : (
        <circle
          r={162}
          strokeWidth={8}
          strokeOpacity={0.45}
          strokeDasharray={dashes(162, [1, 5])}
        />
      )}
      <circle r={124} strokeWidth={1.5} strokeOpacity={0.8} />
      <circle r={COIL_RADIUS} strokeWidth={15} strokeDasharray={dashes(COIL_RADIUS, COILS)} />
      <circle
        className="core__filament"
        r={COIL_RADIUS}
        strokeWidth={3}
        strokeDasharray={dashes(COIL_RADIUS, COILS)}
      />
      <circle className="core__disc" r={94} strokeOpacity={0.7} />
    </>
  );
}

/**
 * Noyau de NEXUS : anneaux dont la couleur et le mouvement suivent `state`. Décoratif pour un
 * lecteur d'écran : tout ce qu'il montre est aussi écrit ailleurs dans l'écran.
 */
export function NexusCore({ state, gauge, label, caption, className = "" }: NexusCoreProps) {
  const glow = useId();
  const rings = state === "stopped" ? BROKEN_RINGS : WHOLE_RINGS;
  return (
    <svg
      className={`core core--${state} ${className}`.trim()}
      viewBox="-300 -300 600 600"
      aria-hidden="true"
      focusable="false"
    >
      <defs>
        <radialGradient id={glow}>
          <stop offset="0" stopColor="currentColor" stopOpacity={0.5} />
          <stop offset="0.42" stopColor="currentColor" stopOpacity={0.2} />
          <stop offset="1" stopColor="currentColor" stopOpacity={0} />
        </radialGradient>
      </defs>
      <g className="core__rings">
        <circle r={300} fill={`url(#${glow})`} stroke="none" />
        {[...TICKS, ...rings].map((ring, index) => (
          <RingShape key={index} ring={ring} />
        ))}
        <Gauge fraction={gauge} />
        <Heart waving={WAVING.includes(state)} />
      </g>
      {label === undefined ? null : (
        <text className="core__label" y={caption === undefined ? 10 : 0}>
          {label}
        </text>
      )}
      {caption === undefined ? null : (
        <text className="core__caption" y={28}>
          {caption}
        </text>
      )}
    </svg>
  );
}
