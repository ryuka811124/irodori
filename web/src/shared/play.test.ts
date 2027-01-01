import { describe, expect, it } from 'vitest'
import { announcement, filmTime, localTime, position } from './play'
import type { Emergency } from './types'

const items = (...ms: number[]) => ms.map((ms) => ({ ms }))

describe('position', () => {
  // the same numbers as the test in crates/core/src/playback.rs: preview and display have to agree
  it('walks through the items and starts again', () => {
    const at = (t: number) => Object.values(position(items(5000, 0, 3000), 1000, t)!)
    expect([at(1000), at(5999), at(6000), at(8999), at(9000)]).toEqual([[0, 0], [0, 4999], [2, 0], [2, 2999], [0, 0]])
    expect(at(1000 + 8000 * 365_000 + 6500)).toEqual([2, 1500])
    expect(at(0)).toEqual([2, 2000])
  })
  it('has nothing to play', () => {
    expect(position([], 0, 5)).toBeNull()
    expect(position(items(0, 0), 0, 5)).toBeNull()
  })
})

it('repeats a film that is shorter than its time', () => {
  expect(filmTime(9000, 4)).toBe(1)
  expect(filmTime(3000, 8)).toBe(3)
  expect(filmTime(3000, NaN)).toBe(0)
})

it('shows the most serious announcement and takes turns between equals', () => {
  const e = (id: string, level: Emergency['level'], until = 1e6) => ({ id, level, title: id, body: '', until })
  expect(announcement([e('a', 'notice'), e('b', 'critical'), e('c', 'warning')], 0)?.id).toBe('b')
  const two = [e('a', 'warning'), e('b', 'warning')]
  expect([0, 8000, 16000].map((t) => announcement(two, t)?.id)).toEqual(['a', 'b', 'a'])
  expect(announcement([e('a', 'notice', 5)], 5)).toBeNull()
})

it('knows the time of the place', () => {
  const at = Date.UTC(2027, 0, 3, 15, 30)
  expect(localTime(at, 540)).toEqual({ time: '00:30', date: '1月4日（月）', minutes: 30 })
})
