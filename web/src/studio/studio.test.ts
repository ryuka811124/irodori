import { describe, expect, it } from 'vitest'
import { bytes, clock, colorsFor, COLORS, dayList, length, minutesOf, monday, iso } from './format'
import { lanes, pulled, slotAt, snap } from './geometry'

const screen = { width: 1920, height: 1080 }
describe('layout editor', () => {
  it('snaps to edges and centres, and shows the line', () => {
    const other = { x: 0, y: 0, w: 1400, h: 900 }
    const r = snap({ x: 1394, y: 7, w: 520, h: 700 }, '', [other], screen, 12)
    expect(r).toEqual({ box: { x: 1400, y: 0, w: 520, h: 700 }, guides: { x: [1400], y: [0] } })
    expect(snap({ x: 703, y: 300, w: 500, h: 200 }, '', [], screen, 12).box.x).toBe(710) // centre
    expect(snap({ x: 600, y: 333, w: 500, h: 200 }, '', [], screen, 5)).toEqual({ box: { x: 600, y: 333, w: 500, h: 200 }, guides: { x: [], y: [] } })
  })
  it('never leaves the screen or gets too small', () => {
    expect(snap(pulled({ x: 100, y: 100, w: 300, h: 300 }, '', -900, 5000), '', [], screen, 0).box).toEqual({ x: 0, y: 780, w: 300, h: 300 })
    expect(snap(pulled({ x: 100, y: 100, w: 300, h: 300 }, 'nw', 800, 800), 'nw', [], screen, 0).box).toEqual({ x: 360, y: 360, w: 40, h: 40 })
    expect(snap(pulled({ x: 100, y: 100, w: 300, h: 300 }, 'se', 9000, 9000), 'se', [], screen, 0).box).toEqual({ x: 100, y: 100, w: 1820, h: 980 })
  })
  it('resizing one side keeps the other', () => {
    expect(snap(pulled({ x: 100, y: 100, w: 300, h: 300 }, 'w', -95, 40), 'w', [], screen, 10).box).toEqual({ x: 0, y: 100, w: 400, h: 300 })
  })
})

it('finds the place for a dropped clip', () => {
  expect([0, 49, 51, 149, 151, 999].map((x) => slotAt([100, 100], x))).toEqual([0, 0, 1, 1, 2, 2])
  expect(slotAt([], 10)).toBe(0)
})

it('puts overlapping schedule blocks side by side', () => {
  const b = (id: string, start: number, end: number) => ({ id, start, end })
  const r = Object.fromEntries(lanes([b('all', 0, 1440), b('lunch', 660, 840), b('sale', 780, 900), b('late', 850, 900)]).map((l) => [l.id, [l.lane, l.of]]))
  expect(r).toEqual({ all: [0, 3], lunch: [1, 3], sale: [2, 3], late: [1, 3] })
  expect(lanes([b('a', 0, 60), b('b', 60, 120)]).every((l) => l.of === 1)).toBe(true)
})

it('writes times and sizes', () => {
  expect([length(8000), length(60_000), length(95_000), clock(605), clock(1440), minutesOf('10:05')]).toEqual(['8秒', '1分', '1分35秒', '10:05', '24:00', 605])
  expect([dayList(127), dayList(31), dayList(96), dayList(0b101), bytes(1_234_567), bytes(20)]).toEqual(['毎日', '平日', '土日', '月・水', '1.2 MB', '1 KB'])
  expect(iso(monday(new Date(2027, 0, 3)))).toBe('2026-12-28')
})

it('gives every playlist its own colour while there are enough', () => {
  const ids = ['mall', 'sale', 'tall', 'lobby', 'canteen', 'safety', 'light', 'x']
  const colors = colorsFor(ids)
  expect(new Set(Object.values(colors)).size).toBe(COLORS.length)
  expect(colorsFor(ids.toReversed())).toEqual(colors)
  expect(Object.keys(colorsFor([...ids, 'y', 'z']))).toHaveLength(10)
})
