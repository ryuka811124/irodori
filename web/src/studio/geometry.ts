// Calculations of the layout editor and the calendar, without any drawing.
export type Box = { x: number; y: number; w: number; h: number }
export type Guides = { x: number[]; y: number[] }
export const SMALLEST = 40

const marks = (from: number, size: number) => [from, from + size / 2, from + size]

/** Pulls a moving box to the edges and centres of the others. `handle` is '' for moving, or 'n', 'se' … for resizing. */
export function snap(box: Box, handle: string, others: Box[], screen: { width: number; height: number }, reach: number): { box: Box; guides: Guides } {
  const lines = { x: [...marks(0, screen.width), ...others.flatMap((o) => marks(o.x, o.w))], y: [...marks(0, screen.height), ...others.flatMap((o) => marks(o.y, o.h))] }
  const guides: Guides = { x: [], y: [] }
  const b = { ...box }
  const axis = (pos: 'x' | 'y', size: 'w' | 'h', low: string, high: string, limit: number) => {
    const moving = handle === '' ? marks(b[pos], b[size]) : handle.includes(low) ? [b[pos]] : handle.includes(high) ? [b[pos] + b[size]] : []
    let best: { by: number; line: number } | null = null
    for (const m of moving) for (const line of lines[pos]) if (Math.abs(line - m) <= reach && (!best || Math.abs(line - m) < Math.abs(best.by))) best = { by: line - m, line }
    const by = best?.by ?? 0
    if (best) guides[pos].push(best.line)
    if (handle === '') b[pos] = clamp(b[pos] + by, 0, limit - b[size])
    else if (handle.includes(low)) {
      const end = b[pos] + b[size]
      b[pos] = clamp(b[pos] + by, 0, end - SMALLEST)
      b[size] = end - b[pos]
    } else if (handle.includes(high)) b[size] = clamp(b[size] + by, SMALLEST, limit - b[pos])
  }
  axis('x', 'w', 'w', 'e', screen.width)
  axis('y', 'h', 'n', 's', screen.height)
  return { box: { x: Math.round(b.x), y: Math.round(b.y), w: Math.round(b.w), h: Math.round(b.h) }, guides }
}

/** The box after the pointer moved by (dx, dy), before snapping. */
export function pulled(b: Box, handle: string, dx: number, dy: number): Box {
  if (handle === '') return { ...b, x: b.x + dx, y: b.y + dy }
  const r = { ...b }
  if (handle.includes('w')) [r.x, r.w] = [b.x + dx, b.w - dx]
  if (handle.includes('e')) r.w = b.w + dx
  if (handle.includes('n')) [r.y, r.h] = [b.y + dy, b.h - dy]
  if (handle.includes('s')) r.h = b.h + dy
  return r
}

export const clamp = (n: number, low: number, high: number) => Math.min(Math.max(n, low), Math.max(low, high))

/** Where a dropped clip goes: before the first clip whose middle is to the right of the pointer. */
export function slotAt(widths: number[], x: number): number {
  let left = 0
  for (const [i, w] of widths.entries()) {
    if (x < left + w / 2) return i
    left += w
  }
  return widths.length
}

export type Block = { id: string; start: number; end: number }
/** Side by side where blocks overlap. */
export function lanes<T extends Block>(blocks: T[]): (T & { lane: number; of: number })[] {
  const out: (T & { lane: number; of: number })[] = []
  let cluster: (T & { lane: number; of: number })[] = []
  let end = -1
  const close = () => {
    const of = Math.max(0, ...cluster.map((b) => b.lane)) + 1
    cluster.forEach((b) => (b.of = of))
    cluster = []
  }
  for (const b of [...blocks].sort((a, b) => a.start - b.start || b.end - a.end || a.id.localeCompare(b.id))) {
    if (b.start >= end) close()
    const busy = new Set(cluster.filter((c) => c.end > b.start).map((c) => c.lane))
    let lane = 0
    while (busy.has(lane)) lane++
    const placed = { ...b, lane, of: 1 }
    cluster.push(placed)
    out.push(placed)
    end = Math.max(end, b.end)
  }
  close()
  return out
}
