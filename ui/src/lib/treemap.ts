/** Geometry of a treemap. */
export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** How long the least square rectangle of a row is for its width: 1 is a square. */
function worst(areas: number[], side: number): number {
  const sum = areas.reduce((a, b) => a + b, 0);
  const length = sum / side;
  return Math.max(
    ...areas.map((area) => {
      const other = area / length;
      return Math.max(length / other, other / length);
    }),
  );
}

/**
 * Rectangles as square as possible that fill a surface, each with an area in proportion to its value
 * and in the same order. The values are above zero, from the largest.
 */
export function treemap(
  values: number[],
  width: number,
  height: number,
): Rect[] {
  const sum = values.reduce((a, b) => a + b, 0);
  const areas = values.map((value) => (value / sum) * width * height);
  const rects: Rect[] = [];
  let free: Rect = { x: 0, y: 0, width, height };
  let next = 0;
  while (next < areas.length) {
    // A row fills the shorter side.
    const side = Math.min(free.width, free.height);
    // Rounding left nothing for the values that are too small to see.
    if (!(side > 0)) {
      rects.push({ ...free, width: 0, height: 0 });
      next += 1;
      continue;
    }
    let end = next + 1;
    while (
      end < areas.length &&
      worst(areas.slice(next, end + 1), side) <=
        worst(areas.slice(next, end), side)
    )
      end += 1;
    const row = areas.slice(next, end);
    // Rounding can leave a side of almost nothing, which a small area would go far beyond.
    const length = Math.min(
      row.reduce((a, b) => a + b, 0) / side,
      Math.max(free.width, free.height),
    );
    const isColumn = free.width >= free.height;
    let at = 0;
    for (const area of row) {
      const part = Math.min(area / length, side);
      rects.push(
        isColumn
          ? { x: free.x, y: free.y + at, width: length, height: part }
          : { x: free.x + at, y: free.y, width: part, height: length },
      );
      at += part;
    }
    free = isColumn
      ? { ...free, x: free.x + length, width: Math.max(free.width - length, 0) }
      : {
          ...free,
          y: free.y + length,
          height: Math.max(free.height - length, 0),
        };
    next = end;
  }
  return rects;
}
