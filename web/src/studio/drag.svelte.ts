// Drag and drop with pointer events: works the same with mouse, pen and finger, and inside the desktop window.
export type Load = { type: 'media' | 'playlist' | 'layout'; id: string; label: string; image?: string }
export type Target = { accepts: (l: Load) => boolean; over?: (l: Load, x: number, y: number) => void; leave?: () => void; drop: (l: Load, x: number, y: number) => void }

export const drag = $state<{ load: Load | null; x: number; y: number; good: boolean }>({ load: null, x: 0, y: 0, good: false })
const targets = new Map<Element, Target>()

export const droppable = (target: Target) => (node: Element) => {
  targets.set(node, target)
  return () => void targets.delete(node)
}

export const draggable = (load: () => Load | null) => (node: HTMLElement) => {
  const down = (e: PointerEvent) => {
    if (e.button !== 0) return
    const what = load()
    if (!what) return
    const [x0, y0] = [e.clientX, e.clientY]
    let on: Target | undefined
    const move = (e: PointerEvent) => {
      if (!drag.load && Math.hypot(e.clientX - x0, e.clientY - y0) < 5) return
      e.preventDefault()
      const under = document.elementsFromPoint(e.clientX, e.clientY).map((n) => targets.get(n)).find((t) => t?.accepts(what))
      if (on !== under) on?.leave?.()
      on = under
      on?.over?.(what, e.clientX, e.clientY)
      Object.assign(drag, { load: what, x: e.clientX, y: e.clientY, good: !!on })
    }
    const end = (e: PointerEvent) => {
      removeEventListener('pointermove', move)
      removeEventListener('pointerup', end)
      removeEventListener('pointercancel', end)
      if (!drag.load) return
      // the click after a drag is not meant as a click
      addEventListener('click', stop, { capture: true, once: true })
      setTimeout(() => removeEventListener('click', stop, true))
      on?.leave?.()
      if (e.type === 'pointerup') on?.drop(what, e.clientX, e.clientY)
      drag.load = null
    }
    addEventListener('pointermove', move)
    addEventListener('pointerup', end)
    addEventListener('pointercancel', end)
  }
  const stop = (e: Event) => (e.stopPropagation(), e.preventDefault())
  node.addEventListener('pointerdown', down)
  node.addEventListener('dragstart', stop)
  return () => (node.removeEventListener('pointerdown', down), node.removeEventListener('dragstart', stop))
}

/** For moving something inside one area: calls `move` with the way from the start until the button is released. */
export function pull(e: PointerEvent, move: (dx: number, dy: number, e: PointerEvent) => void, end?: (moved: boolean) => void) {
  if (e.button !== 0) return
  e.preventDefault()
  e.stopPropagation()
  // the keyboard follows: arrow keys, delete and undo are now meant for this, not for the field typed in before
  const own = (e.currentTarget as Element).closest<HTMLElement>('[tabindex]')
  if (own) own.focus({ preventScroll: true })
  else (document.activeElement as HTMLElement | null)?.blur()
  const [x0, y0] = [e.clientX, e.clientY]
  let moved = false
  const go = (e: PointerEvent) => {
    moved ||= Math.hypot(e.clientX - x0, e.clientY - y0) > 2
    if (moved) move(e.clientX - x0, e.clientY - y0, e)
  }
  const up = () => {
    removeEventListener('pointermove', go)
    removeEventListener('pointerup', up)
    removeEventListener('pointercancel', up)
    end?.(moved)
  }
  addEventListener('pointermove', go)
  addEventListener('pointerup', up)
  addEventListener('pointercancel', up)
}
