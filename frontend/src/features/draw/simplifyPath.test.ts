import { describe, expect, it } from "vitest";
import { simplifyPath } from "./simplifyPath";

describe("simplifyPath", () => {
  it("keeps the ends and drops points on a straight line", () => {
    const line = Array.from({ length: 50 }, (_, i) => ({ x: i * 3, y: i * 3 }));
    expect(simplifyPath(line, 2)).toEqual([line[0], line[49]]);
  });

  it("keeps a corner", () => {
    const corner = [
      { x: 0, y: 0 },
      { x: 50, y: 0 },
      { x: 100, y: 0 },
      { x: 100, y: 50 },
      { x: 100, y: 100 },
    ];
    expect(simplifyPath(corner, 2)).toEqual([corner[0], corner[2], corner[4]]);
  });

  it("drops a point closer than epsilon and keeps one farther", () => {
    const wiggle = (dy: number) => [
      { x: 0, y: 0 },
      { x: 50, y: dy },
      { x: 100, y: 0 },
    ];
    expect(simplifyPath(wiggle(1.5), 2)).toHaveLength(2);
    expect(simplifyPath(wiggle(3), 2)).toHaveLength(3);
  });

  it("collapses repeated points and handles tiny inputs", () => {
    expect(simplifyPath([])).toEqual([]);
    expect(simplifyPath([{ x: 1, y: 1 }])).toEqual([{ x: 1, y: 1 }]);
    expect(simplifyPath([{ x: 1, y: 1 }, { x: 1, y: 1 }, { x: 1, y: 1 }])).toEqual([{ x: 1, y: 1 }]);
  });

  it("survives a very long stroke without recursion", () => {
    const long = Array.from({ length: 20_000 }, (_, i) => ({ x: i, y: Math.round(Math.sin(i / 50) * 30) }));
    const out = simplifyPath(long, 2);
    expect(out.length).toBeLessThan(long.length);
    expect(out[0]).toEqual(long[0]);
    expect(out[out.length - 1]).toEqual(long[long.length - 1]);
  });
});
