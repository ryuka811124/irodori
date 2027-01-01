import { colorsFor } from './format'
import type { Emergency, Item, Layout, Now, Programme } from '../shared/types'

export type Role = 'viewer' | 'editor' | 'admin'
export type Group = { name: string; site: string; portrait: boolean; fallback: string | null }
export type PlaylistItem = { media: string; ms: number; fit: string }
export type Playlist = { name: string; items: PlaylistItem[] }
export type Entry = { name: string; groups: string[]; layout: string; from: string; until: string | null; days: number; start: number; end: number; priority: number; color: string }
export type Doc<T> = T & { id: string; version: number }
export type Media = { id: string; name: string; kind: 'image' | 'video'; state: 'waiting' | 'working' | 'ready' | 'failed'; progress: number; problem: string | null; sha: string | null; size: number; width: number | null; height: number | null; ms: number | null; thumb: string | null; created: number; author: string }
export type Device = { id: string; name: string; group: string; width: number; height: number; seen: number; online: boolean; status: { active: string | null; next: string | null; done: number; total: number; cache: number; clock_offset: number; problem: string | null } }
export type Release = { changed: boolean; hash: string | null; at: number | null; author: string | null }
export type Alert = { emergency: Emergency; groups: string[]; at: number; author: string; shown: number }
export type Data = {
  user: { login: string; name: string; role: Role }
  server_time: number
  utc_offset: number
  groups: Doc<Group>[]
  playlists: Doc<Playlist>[]
  layouts: Doc<Layout>[]
  entries: Doc<Entry>[]
  media: Media[]
  devices: Device[]
  releases: Record<string, Release>
  now: Record<string, Now>
  emergencies: Alert[]
  log: { id: number; at: number; who: string; what: string }[]
}
type Bodies = { group: Group; playlist: Playlist; layout: Layout; entry: Entry }
export type Kind = keyof Bodies
const LISTS = { group: 'groups', playlist: 'playlists', layout: 'layouts', entry: 'entries' } as const

export const newId = () => crypto.randomUUID().slice(0, 8)
const SAVED = 'irodori'

class Studio {
  server = ''
  token = ''
  mediaKey = ''
  data = $state.raw<Data | null>(null)
  connected = $state(false)
  programmes = $state.raw<Record<string, Programme>>({})
  toast = $state.raw<{ text: string; bad: boolean } | null>(null)
  undoable = $state(0)
  #colors = $derived(colorsFor(this.data?.playlists.map((p) => p.id) ?? []))
  #offset = 0
  #socket: WebSocket | null = null
  #pending = new Map<string, { timer: number; saving: boolean }>()
  #before: { kind: Kind; id: string; body: Bodies[Kind] }[] = []
  #reload = 0
  #asked = new Set<string>()
  #toastTimer = 0

  constructor() {
    const saved = JSON.parse(localStorage.getItem(SAVED) ?? '{}')
    this.server = saved.server ?? ('__TAURI_INTERNALS__' in window ? 'http://127.0.0.1:8036' : location.origin)
    ;[this.token, this.mediaKey] = [saved.token ?? '', saved.mediaKey ?? '']
    if (this.token) void this.start()
  }

  /** The clock of the server. */
  time = () => Date.now() + this.#offset
  url = (sha: string) => `${this.server}/api/files/${sha}?k=${this.mediaKey}`
  get role() { return this.data?.user.role ?? 'viewer' }
  get canEdit() { return this.role !== 'viewer' }
  get isAdmin() { return this.role === 'admin' }

  say(text: string, bad = false) {
    this.toast = { text, bad }
    clearTimeout(this.#toastTimer)
    this.#toastTimer = window.setTimeout(() => (this.toast = null), bad ? 6000 : 3500)
  }

  // ── talking to the server ──
  async call<T = unknown>(method: string, path: string, body?: unknown): Promise<T> {
    const form = body instanceof FormData
    const r = await fetch(this.server + path, {
      method,
      headers: { authorization: `Bearer ${this.token}`, ...(body && !form ? { 'content-type': 'application/json' } : {}) },
      body: form ? body : body ? JSON.stringify(body) : undefined,
    }).catch(() => { throw new Problem(0, 'サーバーに接続できません') })
    const text = await r.text()
    if (r.status === 401 && this.token) this.#leave()
    if (!r.ok) throw new Problem(r.status, (text.startsWith('{') && JSON.parse(text).error) || `エラー ${r.status}`)
    return (text ? JSON.parse(text) : null) as T
  }
  /** For buttons: says what went wrong and returns whether it worked. */
  async act(work: Promise<unknown>, done?: string): Promise<boolean> {
    try {
      await work
      if (done) this.say(done)
      return true
    } catch (e) {
      this.say((e as Error).message, true)
      return false
    }
  }

  async login(server: string, login: string, password: string) {
    this.server = server.replace(/\/+$/, '')
    const r = await this.call<{ token: string; media_key: string }>('POST', '/api/login', { login, password })
    ;[this.token, this.mediaKey] = [r.token, r.media_key]
    localStorage.setItem(SAVED, JSON.stringify({ server: this.server, token: this.token, mediaKey: this.mediaKey }))
    await this.start()
  }
  logout() {
    void this.call('POST', '/api/logout').catch(() => {})
    this.#leave()
  }
  #leave() {
    this.token = ''
    this.data = null
    localStorage.setItem(SAVED, JSON.stringify({ server: this.server }))
    this.#socket?.close()
  }

  async start() {
    await this.load().catch(() => {})
    if (this.token) this.#listen()
  }
  async load() {
    const sent = Date.now()
    const fresh = await this.call<Data>('GET', '/api/state')
    this.#offset = fresh.server_time - (sent + Date.now()) / 2
    // what is being edited here is newer than what the server sends back
    const old = this.data
    if (old) for (const key of this.#pending.keys()) {
      const [kind, id] = key.split('/') as [Kind, string]
      const mine = (old[LISTS[kind]] as Doc<unknown>[]).find((d) => d.id === id)
      const list = fresh[LISTS[kind]] as Doc<unknown>[]
      const i = list.findIndex((d) => d.id === id)
      if (mine && i >= 0) list[i] = { ...(mine as Doc<object>), version: Math.max((mine as Doc<object>).version, list[i]!.version) }
      else if (mine) list.push(mine)
    }
    this.data = fresh
  }
  #soon() {
    clearTimeout(this.#reload)
    this.#reload = window.setTimeout(() => void this.load().catch(() => {}), 120)
  }
  #listen() {
    const socket = new WebSocket(`${this.server.replace(/^http/, 'ws')}/api/live`)
    this.#socket = socket
    socket.onopen = () => (socket.send(this.token), (this.connected = true))
    socket.onclose = () => {
      this.connected = false
      if (this.token && this.#socket === socket) setTimeout(() => this.token && this.#listen(), 1000 + Math.random() * 1500)
    }
    socket.onmessage = (e) => {
      const m = JSON.parse(e.data)
      const d = this.data
      if (m.type === 'changed' || !d) return this.#soon()
      if (m.type === 'now') this.data = { ...d, now: m.now }
      if (m.type === 'progress') this.data = { ...d, media: d.media.map((x) => (x.id === m.media ? { ...x, progress: m.progress } : x)) }
      if (m.type === 'devices') {
        const news = new Map<string, Device>(m.devices.map((x: Device) => [x.id, x]))
        if (m.devices.some((x: Device) => !d.devices.some((y) => y.id === x.id))) this.#soon()
        this.data = { ...d, devices: d.devices.map((x) => news.get(x.id) ?? x), emergencies: d.emergencies.map((a) => ({ ...a, shown: m.shown[a.emergency.id] ?? a.shown })) }
      }
    }
  }

  /** A published programme, fetched once. */
  programme(hash: string | null | undefined): Programme | null {
    if (!hash) return null
    const have = this.programmes[hash]
    if (!have && !this.#asked.has(hash)) {
      this.#asked.add(hash)
      void this.call<Programme>('GET', `/api/programmes/${hash}`).then((p) => (this.programmes = { ...this.programmes, [hash]: p }), () => this.#asked.delete(hash))
    }
    return have ?? null
  }

  // ── documents: changed on the screen at once, saved a moment later ──
  get<K extends Kind>(kind: K, id: string | null | undefined): Doc<Bodies[K]> | undefined {
    return (this.data?.[LISTS[kind]] as unknown as Doc<Bodies[K]>[] | undefined)?.find((d) => d.id === id)
  }
  /** Remembers the present state for "undo". Call once before a drag, not for every step of it. */
  mark(kind: Kind, id: string) {
    const d = this.get(kind, id)
    if (!d) return
    this.#before.push({ kind, id, body: body(d) as Bodies[Kind] })
    if (this.#before.length > 100) this.#before.shift()
    this.undoable = this.#before.length
  }
  undo() {
    const last = this.#before.pop()
    this.undoable = this.#before.length
    if (last && this.get(last.kind, last.id)) this.edit(last.kind, last.id, last.body, false)
  }
  edit<K extends Kind>(kind: K, id: string, change: Partial<Bodies[K]>, undo = true) {
    if (!this.data || !this.canEdit) return
    if (undo) this.mark(kind, id)
    const list = this.data[LISTS[kind]] as unknown as Doc<Bodies[K]>[]
    this.data = { ...this.data, [LISTS[kind]]: list.map((d) => (d.id === id ? { ...d, ...change } : d)) }
    this.#save(kind, id)
  }
  create<K extends Kind>(kind: K, content: Bodies[K], id = newId()): string {
    if (!this.data || !this.canEdit) return id
    const list = this.data[LISTS[kind]] as unknown as Doc<Bodies[K]>[]
    this.data = { ...this.data, [LISTS[kind]]: [...list, { ...content, id, version: 0 }] }
    this.#save(kind, id, 0)
    return id
  }
  #save(kind: Kind, id: string, wait = 350) {
    const key = `${kind}/${id}`
    const p = this.#pending.get(key) ?? { timer: 0, saving: false }
    this.#pending.set(key, p)
    clearTimeout(p.timer)
    p.timer = window.setTimeout(async () => {
      if (p.saving) return this.#save(kind, id) // one at a time, so that versions stay in order
      const d = this.get(kind, id)
      if (!d) return void this.#pending.delete(key)
      const sent = p.timer
      p.saving = true
      try {
        const { version } = await this.call<{ version: number }>('PUT', `/api/docs/${kind}/${id}`, { version: d.version, body: body(d) })
        const list = this.data![LISTS[kind]] as Doc<unknown>[]
        this.data = { ...this.data!, [LISTS[kind]]: list.map((x) => (x.id === id ? { ...(x as Doc<object>), version } : x)) }
      } catch (e) {
        this.#pending.delete(key)
        this.say((e as Error).message, true)
        await this.load().catch(() => {})
      }
      p.saving = false
      if (p.timer === sent) this.#pending.delete(key)
    }, wait)
  }
  /** Saves what is still waiting. Publishing takes what the server has, and the last change must be part of it. */
  async saved() {
    if (!this.#pending.size) return
    for (const key of this.#pending.keys()) this.#save(...(key.split('/') as [Kind, string]), 0)
    for (let i = 0; this.#pending.size && i < 200; i++) await new Promise((done) => setTimeout(done, 25))
    await this.load().catch(() => {})
  }
  async remove(kind: Kind, id: string) {
    const name = this.get(kind, id)?.name
    return this.act(this.call('DELETE', `/api/docs/${kind}/${id}`).then(() => this.load()), `「${name}」を削除しました`)
  }

  colorOf = (id: string | null) => this.#colors[id ?? ''] ?? '#64748b'
  media = (id: string) => this.data?.media.find((m) => m.id === id)
  /** The items of a playlist as the displays will get them. */
  items = (p: Playlist | undefined): Item[] =>
    (p?.items ?? []).flatMap((i) => {
      const m = this.media(i.media)
      return m?.state === 'ready' && m.sha ? [{ file: m.sha, poster: m.thumb ?? undefined, video: m.kind === 'video', ms: i.ms, fit: i.fit }] : []
    })
  /** A layout as it is being edited, ready for a preview. */
  draft(l: Layout | undefined): Programme | null {
    if (!l || !this.data) return null
    return { group: '', utc_offset: this.data.utc_offset, fallback: 'x', layouts: { x: l }, playlists: Object.fromEntries(this.data.playlists.map((p) => [p.id, { name: p.name, items: this.items(p) }])) }
  }
}

export class Problem extends Error {
  constructor(public status: number, message: string) { super(message) }
}
function body<T>(d: Doc<T>): T {
  const { id: _, version: __, ...rest } = d
  return rest as T
}

export const studio = new Studio()
