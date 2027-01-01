import type { Emergency, Item } from './types'

/** The same rule as `playback::position` in crates/core: the place in the list follows from the clock alone. */
export function position(items: Pick<Item, 'ms'>[], since: number, at: number): { index: number; elapsed: number } | null {
  const total = items.reduce((sum, i) => sum + i.ms, 0)
  if (total === 0) return null
  let rest = (((at - since) % total) + total) % total
  for (const [index, { ms }] of items.entries()) {
    if (rest < ms) return { index, elapsed: rest }
    rest -= ms
  }
  return null
}

/** Where a film of this length should be. Shorter films start again until their time is over. */
export const filmTime = (elapsed: number, duration: number) => (duration > 0 ? (elapsed / 1000) % duration : 0)

const LEVELS = { notice: 0, warning: 1, critical: 2 }
/** The most serious announcement; of several equal ones, eight seconds each. */
export function announcement(list: Emergency[], at: number): Emergency | null {
  const live = list.filter((e) => e.until > at)
  const top = Math.max(...live.map((e) => LEVELS[e.level]))
  const worst = live.filter((e) => LEVELS[e.level] === top)
  return worst[Math.floor(at / 8000) % worst.length] ?? null
}

/** Date and time at the place of the display, whatever the computer is set to. */
export function localTime(at: number, utcOffset: number) {
  const d = new Date(at + utcOffset * 60_000)
  const two = (n: number) => String(n).padStart(2, '0')
  return { time: `${two(d.getUTCHours())}:${two(d.getUTCMinutes())}`, date: `${d.getUTCMonth() + 1}月${d.getUTCDate()}日（${'日月火水木金土'[d.getUTCDay()]}）`, minutes: d.getUTCHours() * 60 + d.getUTCMinutes() }
}
