// Géométrie du noyau (ADR-0021), dans un repère centré en 0, de -300 à 300.

const FULL_TURN = 360;
/** Cran de la jauge, puis l'espace qui le suit, en degrés. */
const GAUGE_CELL = [1.9, 1.1] as const;
const GAUGE_CELLS = 120;

function radians(degrees: number): number {
  return (degrees * Math.PI) / 180;
}

function point(radius: number, degrees: number): string {
  // 0° en haut, sens des aiguilles d'une montre.
  const angle = radians(degrees - 90);
  return `${(radius * Math.cos(angle)).toFixed(1)} ${(radius * Math.sin(angle)).toFixed(1)}`;
}

/** `stroke-dasharray` d'un cercle de rayon `radius`, à partir d'arcs donnés en degrés. */
export function dashes(radius: number, arcs: readonly number[]): string {
  return arcs.map((degrees) => (radians(degrees) * radius).toFixed(1)).join(" ");
}

/** Nombre de crans allumés pour `fraction`, ramenée entre 0 et 1. */
export function litCells(fraction: number): number {
  return Math.round(Math.min(1, Math.max(0, fraction)) * GAUGE_CELLS);
}

/** Pointillé de la jauge : `lit` crans, puis plus rien jusqu'au tour complet. */
export function gaugeDashes(radius: number, lit: number): string {
  const cells = Array.from({ length: lit }, () => GAUGE_CELL).flat();
  return dashes(radius, [...cells, 0, FULL_TURN]);
}

/** Arc de cercle de `from` à `to` degrés. */
export function arcPath(radius: number, from: number, to: number): string {
  const large = to - from > FULL_TURN / 2 ? 1 : 0;
  const r = String(radius);
  return `M${point(radius, from)}A${r} ${r} 0 ${String(large)} 1 ${point(radius, to)}`;
}

/** Onde de la réponse : `count` rayons de longueur variable, toujours les mêmes. */
export function wavePath(radius: number, count: number, amplitude: number): string {
  return Array.from({ length: count }, (_, index) => {
    const degrees = (FULL_TURN * index) / count;
    const swell = Math.abs(Math.sin(index * 0.21) * Math.cos(index * 0.083 + 8));
    const ripple = 0.7 + 0.3 * Math.sin(index * 2.4);
    const length = 3 + amplitude * (0.25 + 0.75 * swell) * ripple;
    return `M${point(radius, degrees)}L${point(radius + length, degrees)}`;
  }).join("");
}
