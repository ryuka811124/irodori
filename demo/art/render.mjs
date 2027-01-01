// node demo/art/render.mjs [id …]   Writes the posters (JPEG) and films (MP4) to demo/media.
import { spawn } from 'node:child_process'
import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'
import path from 'node:path'

const here = path.dirname(fileURLToPath(import.meta.url))
const { chromium } = createRequire(path.join(here, '../../web/package.json'))('@playwright/test')
const NAMES = { sale: '冬の大セール', berry: 'いちごフェア', floor: '館内案内', bakery: 'パン工房こむぎ', welcome: 'ようこそ', menu: '社員食堂の献立', safety: '指差し呼称', record: '無災害記録', light: 'イルミネーション', fire: '火の用心', 'sale-tall': '冬の大セール（縦）', 'berry-tall': 'いちごフェア（縦）', sea: '海とモール', 'sale-film': '冬の大セール（動画）', 'berry-film': 'いちごフェア（動画）', 'safety-film': '機械の安全', 'light-film': 'イルミネーション（動画）', 'cafe-tall': 'ゆずティー（縦・動画）' }
const FPS = 25
const only = process.argv.slice(2)

const browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL || undefined })
const probe = await browser.newPage()
await probe.goto(`file://${here}/art.html`)
const queue = (await probe.evaluate(() => window.list)).filter((a) => !only.length || only.includes(a.id))
await probe.close()

async function work() {
  for (let a; (a = queue.shift()); ) {
    const page = await browser.newPage({ viewport: a.tall ? { width: 1080, height: 1920 } : { width: 1920, height: 1080 } })
    await page.goto(`file://${here}/art.html#${a.id}`)
    await page.evaluate(() => document.fonts.ready)
    const out = path.join(here, '../media', NAMES[a.id])
    if (!a.seconds) await page.screenshot({ path: `${out}.jpg`, type: 'jpeg', quality: 92 })
    else {
      const ffmpeg = spawn('ffmpeg', ['-v', 'error', '-y', '-f', 'image2pipe', '-c:v', 'mjpeg', '-r', `${FPS}`, '-i', '-', '-c:v', 'libx264', '-crf', '20', '-preset', 'medium', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', `${out}.mp4`], { stdio: ['pipe', 'inherit', 'inherit'] })
      const end = new Promise((r) => ffmpeg.on('close', r))
      for (let f = 0; f < a.seconds * FPS; f++) {
        await page.evaluate((ms) => window.at(ms), (f * 1000) / FPS)
        ffmpeg.stdin.write(await page.screenshot({ type: 'jpeg', quality: 95 }))
      }
      ffmpeg.stdin.end()
      await end
    }
    console.log(NAMES[a.id])
    await page.close()
  }
}
await Promise.all([work(), work(), work()])
await browser.close()
