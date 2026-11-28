import { describe, expect, it } from "vitest";
import "./helpers";
import { mount } from "@vue/test-utils";
import MaterialGraph from "@/Components/Character/MaterialDist/MaterialGraph.vue";
import {
  graph_points,
  hover_xs,
  line_points,
  snap_owned,
  step_mode,
  y_at,
  y_max,
} from "@/Components/Character/MaterialDist/GraphData";

const DATA: [number, number][] = [
  [0, 0.2],
  [10, 0.6],
  [20, 1],
];
const pts = (data = DATA, cumulative = true, upside = false, hist = false) =>
  graph_points(data, cumulative, upside, hist);

describe("MaterialGraph input", () => {
  it("shows the empty message without data", () => {
    const w = mount(MaterialGraph, {
      props: { data: null, cumulative: true, materialLabel: "Red" },
    });
    expect(w.text()).toContain("This material is never used");
  });

  it("keeps cumulative points, drops non-finite ones, or takes slopes", () => {
    expect(pts([...DATA, [30, NaN]]).map((p) => p.y)).toEqual([0.2, 0.6, 1]);
    const slopes = pts(DATA, false);
    expect(slopes.map((p) => p.y)).toEqual(
      [0.02, 0.04, 0.04].map((v) => expect.closeTo(v)),
    );
    expect(slopes.map((p) => p.cumulativeY)).toEqual([0.2, 0.6, 1]);
    // upside down slopes the other way
    const up = pts(
      [
        [0, 0.8],
        [1, 0.3],
      ],
      false,
      true,
    );
    expect(up.map((p) => p.y)).toEqual([
      expect.closeTo(0.2),
      expect.closeTo(0.5),
    ]);
  });

  it("steps a histogram or a repeated CDF value", () => {
    expect(step_mode(pts(), false, false)).toBe(false);
    expect(step_mode(pts(), true, false)).toBe("after");
    const repeated = pts([
      [0, 0],
      [10, 0.5],
      [20, 0.5],
      [30, 1],
    ]);
    expect(step_mode(repeated, false, false)).toBe("middle");
  });

  it("a histogram starts one bar left and is hovered at bar centres", () => {
    const p = pts([
      [10, 0.2],
      [20, 0.6],
      [30, 1],
    ]);
    expect(line_points(p, true)[0]).toEqual({ x: 0, y: 0 });
    expect(line_points(p, false)[0]).toEqual({ x: 10, y: 0 });
    expect(hover_xs(p, true)).toEqual([5, 15, 25]);
    expect(y_at(p, 3, "after")).toBe(0.2);
  });

  it("annotations meet the line, and the y override is cumulative only", () => {
    expect(y_at(pts(), 5, false)).toBeCloseTo(0.4);
    expect(y_at(pts(), 14, "middle")).toBe(0.6);
    expect(y_max(pts(), true, 2)).toBe(2);
    expect(y_max(pts(DATA, false), false, 2)).toBeCloseTo(0.04);
  });

  it("snaps the inner point nearest the owned amount", () => {
    const grid: [number, number][] = [
      [0, 0.1],
      [10, 0.3],
      [20, 0.6],
      [30, 1],
    ];
    expect(snap_owned(grid, 12, 0.35)).toEqual({
      data: [
        [0, 0.1],
        [12, 0.35],
        [20, 0.6],
        [30, 1],
      ],
      index: 1,
    });
    // an end keeps its place, outside or missing is nothing
    expect(snap_owned(grid, 28, 0.9)).toEqual({ data: grid, index: 3 });
    expect(snap_owned(grid, 31, 1).index).toBe(-1);
    expect(snap_owned(grid, null, 1).index).toBe(-1);
  });

  it("keeps the first slope on the grid gap when point 1 is moved", () => {
    const moved = pts(
      [
        [0, 0.1],
        [4, 0.3],
        [20, 0.6],
        [30, 1],
      ],
      false,
    );
    expect(moved.map((p) => p.y)).toEqual(
      [0.01, 0.05, 0.01875, 0.04].map((v) => expect.closeTo(v)),
    );
  });
});
