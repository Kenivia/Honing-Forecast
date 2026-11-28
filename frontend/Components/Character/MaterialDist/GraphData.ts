import { FLOAT_TOL } from "@/Utils/Constants";

// MaterialGraph's input, in data units: Chart.js does the drawing.
export type GraphPoint = {
  x: number;
  y: number;
  cumulativeY: number; // the raw cumulative value, whatever y is
};
// "after" (Chart.js naming) bars span [previous x, x]; "middle" bars are centred on their point
export type StepMode = false | "after" | "middle";

// The cumulative points as given, or their slopes. A flat slope keeps the previous one for one point.
export function graph_points(
  data: [number, number][] | null | undefined,
  cumulative: boolean,
  upside_down: boolean,
  histogram: boolean,
): GraphPoint[] {
  if (!Array.isArray(data)) return [];
  const pts = data
    .map(([x, y]) => [Number(x ?? 0), Number(y ?? 0)])
    .filter(([x, y]) => Number.isFinite(x) && Number.isFinite(y));
  if (cumulative || pts.length < 2)
    return pts.map(([x, y]) => ({ x, y, cumulativeY: y }));

  // the first point's mass sits one grid gap below it
  const gap = grid_gap(pts.map(([x]) => x));
  let prev_slope = 0;
  return pts.map(([x, y], i) => {
    if (i === 0) {
      const dx = gap;
      prev_slope = dx === 0 ? 0 : (upside_down ? 1 - y : y) / dx;
      return { x, y: prev_slope, cumulativeY: y };
    }
    const [px, py] = pts[i - 1];
    const dx = x - px;
    const slope = dx === 0 ? 0 : ((y - py) * (upside_down ? -1 : 1)) / dx;
    if (!histogram && Math.abs(slope) < FLOAT_TOL) {
      const out = { x, y: prev_slope, cumulativeY: y };
      prev_slope = 0;
      return out;
    }
    prev_slope = slope;
    return { x, y: slope, cumulativeY: y };
  });
}

// A histogram, or a CDF with a repeated value (between its first and 1), is drawn in steps.
export function step_mode(
  pts: GraphPoint[],
  histogram: boolean,
  upside_down: boolean,
): StepMode {
  if (histogram) return "after";
  if (upside_down || !pts.length) return false;
  const inner = pts
    .map((p) => p.cumulativeY)
    .filter((c) => c !== pts[0].cumulativeY && c !== 1.0);
  return inner.length !== new Set(inner).size ? "middle" : false;
}

// The grid is uniform but one inner point may be moved (snap_owned), so the span gives the gap.
export const grid_gap = (xs: number[]) =>
  xs.length < 2 ? 0 : (xs[xs.length - 1] - xs[0]) / (xs.length - 1);

// The inner point nearest `owned` becomes (owned, y); an end stays, and its index is still given.
export function snap_owned(
  data: [number, number][],
  owned: number | null | undefined,
  y: number | null | undefined,
): { data: [number, number][]; index: number } {
  if (
    owned == null ||
    y == null ||
    !data.length ||
    owned < data[0][0] ||
    owned > data[data.length - 1][0]
  )
    return { data, index: -1 };
  const index = nearest_index(
    data.map(([x]) => x),
    owned,
  );
  if (index === 0 || index === data.length - 1) return { data, index };
  const out = data.slice();
  out[index] = [owned, y];
  return { data: out, index };
}

// A histogram's first point gets a bar one gap wide to its left, cut at 0.
export function first_bar_x(pts: GraphPoint[]): number {
  if (pts.length < 2) return pts[0]?.x ?? 0;
  return Math.max(0, pts[0].x - grid_gap(pts.map((p) => p.x)));
}

// The line as drawn, from the baseline at its left edge.
export function line_points(pts: GraphPoint[], histogram: boolean) {
  if (!pts.length) return [];
  const start = histogram ? first_bar_x(pts) : pts[0].x;
  return [{ x: start, y: 0 }, ...pts.map(({ x, y }) => ({ x, y }))];
}

// Where each point is hovered: a histogram bar at its centre.
export function hover_xs(pts: GraphPoint[], histogram: boolean): number[] {
  if (!histogram) return pts.map((p) => p.x);
  return pts.map(
    (p, i) => ((i === 0 ? first_bar_x(pts) : pts[i - 1].x) + p.x) / 2,
  );
}

export const nearest_index = (xs: number[], x: number) =>
  xs.reduce(
    (best, v, i) => (Math.abs(v - x) < Math.abs(xs[best] - x) ? i : best),
    0,
  );

export function y_max(
  pts: GraphPoint[],
  cumulative: boolean,
  override?: number,
): number {
  if (!pts.length) return 1;
  if (override && cumulative) return override;
  return Math.max(1e-9, ...pts.map((p) => p.y));
}

// The line's height at x, where an annotation meets it.
export function y_at(pts: GraphPoint[], x: number, mode: StepMode): number {
  if (!pts.length) return 0;
  if (x < pts[0].x)
    return mode === "after" && x >= first_bar_x(pts) ? pts[0].y : 0;
  for (let i = 1; i < pts.length; i++) {
    const [a, b] = [pts[i - 1], pts[i]];
    if (x > b.x) continue;
    if (mode === "middle") return x < (a.x + b.x) / 2 ? a.y : b.y;
    if (mode === "after") return b.y;
    const dx = b.x - a.x;
    return dx === 0 ? a.y : a.y + ((b.y - a.y) * (x - a.x)) / dx;
  }
  return pts[pts.length - 1].y;
}
