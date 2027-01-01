// The same shapes as in crates/core and crates/server.
export type Content =
  | { kind: 'playlist'; playlist: string | null }
  | { kind: 'text'; text: string; size: number; color: string; fill: string; align: string }
  | { kind: 'ticker'; text: string; size: number; color: string; fill: string; speed: number }
  | { kind: 'clock'; size: number; color: string; fill: string; date: boolean }
export type Zone = { id: string; x: number; y: number; w: number; h: number } & Content
export type Layout = { name: string; width: number; height: number; background: string; zones: Zone[] }
export type Item = { file: string; poster?: string; video: boolean; ms: number; fit: string }
export type Playlist = { name: string; items: Item[] }
export type Programme = {
  group: string
  utc_offset: number
  fallback: string | null
  layouts: Record<string, Layout>
  playlists: Record<string, Playlist>
}
export type Now = { layout: string | null; slot: string | null; since: number }
export type Level = 'notice' | 'warning' | 'critical'
export type Emergency = { id: string; level: Level; title: string; body: string; until: number }

/** What a display tells its own page. */
export type View = {
  code: string | null
  name: string
  online: boolean
  hash: string | null
  programme: Programme | null
  now: Now | null
  clock_offset: number
  emergencies: Emergency[]
  identify: boolean
  next: string | null
  done: number
  total: number
}
