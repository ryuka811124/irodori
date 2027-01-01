// From an empty server to a picture on a wall: the studio in a browser, the real server, and a real display next to it.
import { type ChildProcess, execFileSync, spawn } from 'node:child_process'
import { mkdtempSync, rmSync } from 'node:fs'
import { createServer } from 'node:net'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { type Locator, type Page, expect, test } from '@playwright/test'

test.describe.configure({ mode: 'serial' })
const root = path.resolve(import.meta.dirname, '../..')
const dir = mkdtempSync(path.join(tmpdir(), 'irodori-e2e-'))
const started: ChildProcess[] = []
let studio: Page, screen: Page, url: string, display: string, server: ChildProcess

const port = () => new Promise<number>((done) => { const s = createServer().listen(0, '127.0.0.1', () => { const { port } = s.address() as { port: number }; s.close(() => done(port)) }) })
const run = (program: string, args: string[], env = {}) => { const p = spawn(path.join(root, 'target/debug', program), args, { env: { ...process.env, RUST_LOG: 'warn', ...env }, stdio: 'inherit' }); started.push(p); return p }
const serve = () => (server = run('irodori-server', [], { IRODORI_DATA: path.join(dir, 'server'), IRODORI_ADDRESS: url.slice(7), IRODORI_ADMIN_PASSWORD: 'e2e-password', MINIO_FOLDER: path.basename(dir) }))
const up = (at: string) => expect.poll(() => fetch(at).then((r) => r.ok, () => false), { timeout: 15_000 }).toBe(true)

async function drag(page: Page, from: Locator, to: Locator, place = { x: 0.5, y: 0.5 }) {
  const [a, b] = [(await from.boundingBox())!, (await to.boundingBox())!]
  await page.mouse.move(a.x + a.width / 2, a.y + Math.min(a.height / 2, 30))
  await page.mouse.down()
  await page.mouse.move(b.x + b.width * place.x - 20, b.y + b.height * place.y, { steps: 6 })
  await page.mouse.move(b.x + b.width * place.x, b.y + b.height * place.y, { steps: 3 })
  await page.mouse.up()
}
const go = (name: string) => studio.getByRole('navigation').getByRole('link', { name }).click()
const publish = async () => {
  await studio.getByRole('button', { name: /^配信/ }).click()
  await studio.getByRole('button', { name: 'グループに配信する' }).click()
  await expect(studio.getByRole('dialog')).toBeHidden()
}

test.beforeAll(async ({ browser }) => {
  url = `http://127.0.0.1:${await port()}`
  serve()
  await up(`${url}/health`)
  const own = await port()
  run('irodori-agent', ['--server', url, '--dir', path.join(dir, 'display'), '--port', `${own}`])
  display = `http://127.0.0.1:${own}`
  await up(display)
  studio = await browser.newPage()
  screen = await browser.newPage({ viewport: { width: 960, height: 540 } })
  for (const p of [studio, screen]) p.on('pageerror', (e) => { throw e })
  await screen.goto(display)
})
test.afterAll(() => {
  started.forEach((p) => p.kill('SIGKILL'))
  rmSync(dir, { recursive: true, force: true })
})

test('logs in, and says so when the password is wrong', async () => {
  await studio.goto(url)
  await studio.getByLabel('ユーザー名').fill('admin')
  await studio.getByLabel('パスワード').fill('wrong')
  await studio.getByRole('button', { name: 'ログイン' }).click()
  await expect(studio.getByRole('alert')).toContainText('パスワードが違います')
  await studio.getByLabel('パスワード').fill('e2e-password')
  await studio.getByRole('button', { name: 'ログイン' }).click()
  await expect(studio.getByText('サーバー接続中')).toBeVisible()
})

test('uploads a picture and a film and builds a playlist by dragging', async () => {
  const film = path.join(dir, '海の動画.mp4')
  const picture = path.join(dir, '青い絵.png')
  execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', 'color=c=0x1188cc:s=640x360:r=25:d=2', film])
  execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', 'color=c=0x2040c0:s=640x360', '-frames:v', '1', picture])
  await go('スタジオ')
  await studio.locator('input[type=file]').setInputFiles([film, picture])
  const thumb = (name: string) => studio.locator('.thumb.ready', { hasText: name })
  await expect(thumb('海の動画')).toBeVisible({ timeout: 30_000 })
  await expect(thumb('青い絵')).toBeVisible({ timeout: 30_000 })
  await studio.getByRole('button', { name: '新規' }).click()
  await studio.getByLabel('プレイリストの名前').fill('海の案内')
  await studio.getByLabel('プレイリストの名前').press('Enter')
  await drag(studio, thumb('海の動画'), studio.locator('.lane'), { x: 0.3, y: 0.6 })
  await drag(studio, thumb('青い絵'), studio.locator('.lane'), { x: 0.6, y: 0.6 })
  const clips = studio.locator('.clip')
  await expect(clips).toHaveCount(2)
  await expect(clips.nth(1)).toContainText('8秒')
  // the second clip goes to the front, and its right edge makes it longer
  await drag(studio, clips.nth(1), clips.nth(0), { x: 0.1, y: 0.5 })
  await expect(clips.nth(0)).toContainText('青い絵')
  const edge = (await clips.nth(0).locator('.edge').boundingBox())!
  await studio.mouse.move(edge.x + 5, edge.y + 40)
  await studio.mouse.down()
  await studio.mouse.move(edge.x + 5 + 14 * 4, edge.y + 40, { steps: 5 })
  await studio.mouse.up()
  await expect(clips.nth(0)).toContainText('12秒')
  await studio.keyboard.press('Control+z')
  await expect(clips.nth(0)).toContainText('8秒')
  await expect(studio.locator('.playlist', { hasText: '海の案内' })).toContainText('2 件 ・ 10秒')
})

test('divides the screen in the layout editor', async () => {
  await go('レイアウト')
  await studio.getByRole('button', { name: '横型' }).click()
  await studio.getByLabel('レイアウトの名前').fill('受付')
  await studio.getByLabel('レイアウトの名前').press('Enter')
  const canvas = studio.locator('.canvas')
  await drag(studio, studio.locator('.chipbar', { hasText: '海の案内' }), canvas)
  await expect(canvas.locator('.tag', { hasText: '海の案内' })).toBeVisible()
  await studio.getByRole('button', { name: 'テロップ' }).click()
  await studio.getByLabel('文字', { exact: true }).fill('ただいま受付中です')
  // pulled up roughly to the middle, the band snaps to it exactly
  const box = (await canvas.boundingBox())!
  const band = canvas.getByRole('button', { name: 'ただいま受付中です' })
  const from = (await band.boundingBox())!
  await studio.mouse.move(from.x + 300, from.y + from.height / 2)
  await studio.mouse.down()
  await studio.mouse.move(from.x + 300, box.y + box.height / 2 + 5, { steps: 8 })
  await expect(canvas.locator('.guide.h')).toBeVisible()
  await studio.mouse.up()
  await expect(studio.getByLabel('上')).toHaveValue(String(540 - 60))
  await studio.keyboard.press('Control+z')
  await expect(studio.getByLabel('上')).toHaveValue(String(1080 - 120))
})

test('registers the display by the code on its screen and publishes', async () => {
  const shown = (await screen.locator('strong').innerText()).replace(/\s/g, '')
  expect(shown).toMatch(/^[A-Z2-9]{6}$/)
  await go('端末')
  await studio.getByRole('button', { name: 'グループ' }).click()
  await studio.getByLabel('グループの名前').fill('本社ロビー')
  await studio.getByLabel('グループの名前').press('Enter')
  await studio.getByRole('button', { name: '画面を登録' }).click()
  await studio.getByLabel('番号').fill(shown)
  await studio.getByLabel('画面の名前').fill('受付の左')
  await studio.getByRole('button', { name: '登録する' }).click()
  await expect(studio.getByRole('row', { name: /受付の左/ })).toContainText('接続中')
  await expect(screen.getByText('番組の配信を待っています')).toBeVisible()
  await publish()
  await expect(screen.locator('.line')).toHaveText('ただいま受付中です')
  await expect(screen.locator('.zone img, .zone video').first()).toBeVisible()
  await expect(screen.locator('.zone video')).toBeVisible({ timeout: 15_000 })
  await expect.poll(() => screen.locator('.zone video').evaluate((v: HTMLVideoElement) => v.currentTime)).toBeGreaterThan(0.2)
  await go('モニター')
  await expect(studio.locator('.card', { hasText: '本社ロビー' })).toContainText('最新 1/1')
})

test('plans a week on the calendar and looks ahead', async () => {
  await go('スケジュール')
  await studio.getByLabel('次の週').click()
  await studio.locator('.body').evaluate((b) => b.scrollTo(0, 44 * 8))
  const columns = studio.locator('.columns')
  const body = (await studio.locator('.body').boundingBox())!
  const grid = (await columns.boundingBox())!
  const at = (day: number, hour: number) => [grid.x + (grid.width / 7) * (day + 0.5), body.y + (hour - 8) * 44 + 1] as const
  await studio.mouse.move(...at(1, 10))
  await studio.mouse.down()
  await studio.mouse.move(...at(1, 12), { steps: 8 })
  await studio.mouse.up()
  const block = studio.locator('.block')
  await expect(block).toHaveCount(1)
  await expect(block).toContainText('10:00–12:00')
  await studio.getByRole('button', { name: '平日' }).click()
  await expect(block).toHaveCount(5)
  await drag(studio, studio.locator('.layout', { hasText: '受付' }), studio.locator('.body'), { x: 0.97, y: 0.5 })
  await expect(block).toHaveCount(6)
  await studio.mouse.click(...at(2, 15))
  await expect(studio.getByText(/水曜 15:00 の画面/)).toBeVisible()
  await expect(studio.getByRole('button', { name: /^配信/ }).locator('.count')).toHaveText('1')
})

test('an announcement covers the screen until it is ended', async () => {
  await studio.getByRole('button', { name: '緊急放送' }).click()
  await studio.getByRole('button', { name: '地震' }).click()
  await studio.getByRole('button', { name: '1 台に放送する' }).click()
  await expect(screen.getByRole('heading', { name: '地震が発生しました' })).toBeVisible({ timeout: 2000 })
  await expect(studio.locator('.alert')).toContainText('1 / 1 台に表示')
  await studio.getByRole('button', { name: '終了する' }).click()
  await expect(screen.getByRole('heading')).toBeHidden({ timeout: 2000 })
})

test('the screen plays on without the server, and both come back', async () => {
  server.kill('SIGKILL')
  await expect(screen.getByText('オフライン: 保存済みの番組を再生中')).toBeVisible({ timeout: 20_000 })
  await expect(studio.getByText('再接続しています')).toBeVisible()
  await screen.reload() // even a fresh page finds everything on the disk of the display
  await expect(screen.locator('.line')).toHaveText('ただいま受付中です')
  await expect.poll(() => screen.locator('.zone img').evaluateAll((l) => (l as HTMLImageElement[]).some((i) => i.naturalWidth > 0)), { timeout: 12_000 }).toBe(true)
  serve()
  await expect(studio.getByText('サーバー接続中')).toBeVisible({ timeout: 20_000 })
  await expect(screen.locator('.offline')).toBeHidden({ timeout: 20_000 })
})

test('changes to another layout without a dark moment', async () => {
  await go('レイアウト')
  await studio.getByRole('button', { name: '横型' }).click()
  await studio.getByLabel('レイアウトの名前').fill('全面')
  await studio.getByLabel('レイアウトの名前').press('Enter')
  await drag(studio, studio.locator('.chipbar', { hasText: '海の案内' }), studio.locator('.canvas'))
  await go('スケジュール')
  await studio.getByLabel('予定がない時間のレイアウト').selectOption('全面')
  // from now on every frame: is there a loaded picture in front that is fully visible, or two that are crossing?
  await screen.evaluate(() => {
    const w = window as unknown as { frames: number; dark: number }
    Object.assign(w, { frames: 0, dark: 0 })
    const look = () => {
      const light = [...document.querySelectorAll<HTMLElement>('.zone img, .zone video')].reduce((sum, e) => {
        const there = e instanceof HTMLVideoElement ? e.readyState >= 2 : (e as HTMLImageElement).naturalWidth > 0
        return sum + (there ? +getComputedStyle(e).opacity * +getComputedStyle(e.closest('.view')!).opacity : 0)
      }, 0)
      w.frames++
      if (light < 0.95) w.dark++
      requestAnimationFrame(look)
    }
    look()
  })
  await publish()
  await expect(screen.locator('.line')).toHaveCount(0, { timeout: 10_000 }) // the new layout has no news line
  await screen.waitForTimeout(9000) // and through a change from the picture to the film
  const seen = await screen.evaluate(() => { const w = window as unknown as { frames: number; dark: number }; return { frames: w.frames, dark: w.dark } })
  expect(seen.frames).toBeGreaterThan(100)
  expect(seen.dark).toBe(0)
})
