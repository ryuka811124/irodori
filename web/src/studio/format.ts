export const DAYS = ['月', '火', '水', '木', '金', '土', '日']
export const COLORS = ['#14b8a6', '#f59e0b', '#f43f5e', '#8b5cf6', '#0ea5e9', '#84cc16', '#ec4899', '#f97316']
/** A colour for every playlist. Two share one only when there are more playlists than colours. */
export function colorsFor(ids: string[]): Record<string, string> {
  const out: Record<string, string> = {}
  let free = [...COLORS]
  for (const id of ids.toSorted()) {
    if (!free.length) free = [...COLORS]
    const n = [...id].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7) % free.length
    out[id] = free.splice(n, 1)[0]!
  }
  return out
}

export const two = (n: number) => String(n).padStart(2, '0')
export const clock = (minutes: number) => `${two(Math.floor(minutes / 60))}:${two(minutes % 60)}`
export const minutesOf = (text: string) => { const [h = 0, m = 0] = text.split(':').map(Number); return h * 60 + m }
export function length(ms: number) {
  const s = Math.round(ms / 1000)
  return s < 60 ? `${s}秒` : `${Math.floor(s / 60)}分${s % 60 ? `${two(s % 60)}秒` : ''}`
}
export const bytes = (n: number) => (n < 1e6 ? `${Math.max(1, Math.round(n / 1e3))} KB` : n < 1e9 ? `${(n / 1e6).toFixed(1)} MB` : `${(n / 1e9).toFixed(2)} GB`)
export function ago(at: number, now: number) {
  const s = Math.max(0, Math.round((now - at) / 1000))
  return s < 60 ? 'たった今' : s < 3600 ? `${Math.floor(s / 60)} 分前` : s < 86400 ? `${Math.floor(s / 3600)} 時間前` : `${Math.floor(s / 86400)} 日前`
}
export const stamp = (at: number) => new Intl.DateTimeFormat('ja-JP', { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit', hourCycle: 'h23' }).format(at)
export function dayList(days: number) {
  if (days === 127) return '毎日'
  if (days === 31) return '平日'
  if (days === 96) return '土日'
  return DAYS.filter((_, i) => days & (1 << i)).join('・')
}
export const iso = (d: Date) => `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`
export function monday(d: Date) {
  const m = new Date(d.getFullYear(), d.getMonth(), d.getDate())
  m.setDate(m.getDate() - ((m.getDay() + 6) % 7))
  return m
}
