/**
 * Runs a wallpaper scene (`module.exports = function (canvas) { …; return stop }`) off the main
 * thread, on the OffscreenCanvas the desktop transferred. A scene that throws, loops forever or
 * eats the CPU only breaks this worker; `Wallpaper.tsx` then terminates it.
 *
 * Scenes are written for a page, so this provides what they use there: `canvas.clientWidth/Height`,
 * `window` (resize events, `devicePixelRatio`, `matchMedia`, `innerWidth/Height`),
 * `document.createElement('canvas')` for offscreen layers, and `requestAnimationFrame`.
 *
 * WebKit can lose the canvas's GPU context (its GPU process restarts, e.g. while the Mac sleeps).
 * The restored 2D context has the identity transform, so a scene set up for `devicePixelRatio`
 * draws into a corner and never repaints the rest. Scenes re-measure on `resize`, so one is sent
 * when that is detected: a `contextrestored` event, or a transform that changed between frames.
 */

type Size = { w: number; h: number; dpr: number }

export type ToWorker =
  | { type: 'start'; code: string; canvas: OffscreenCanvas; size: Size; reducedMotion: boolean }
  | { type: 'resize'; size: Size }
  | { type: 'pause'; paused: boolean }

export type FromWorker = { type: 'alive' } | { type: 'error'; message: string }

// The worker's global scope (the project's TS lib is DOM, not WebWorker).
type WorkerScope = EventTarget & {
  postMessage(message: FromWorker): void
  requestAnimationFrame: (cb: FrameRequestCallback) => number
  cancelAnimationFrame: (id: number) => void
  [key: string]: unknown
}
const scope = self as unknown as WorkerScope
const post = (m: FromWorker) => scope.postMessage(m)

let size: Size = { w: 1, h: 1, dpr: 1 }
let reducedMotion = false
let failed = false
// The scene's 2D context, and its transform at the end of the last frame.
let ctx2d: OffscreenCanvasRenderingContext2D | null = null
let lastTransform: DOMMatrix | null = null

function fail(e: unknown) {
  if (failed) return
  failed = true
  post({ type: 'error', message: e instanceof Error ? e.message : String(e) })
}

scope.addEventListener('error', (e) => {
  const ev = e as ErrorEvent
  fail(ev.error ?? ev.message)
})
scope.addEventListener('unhandledrejection', (e) => fail((e as PromiseRejectionEvent).reason))

// ─── Frames: one queue, paused while the desktop is hidden ──────────────────

let queue: [number, FrameRequestCallback][] = []
let nextId = 0
let scheduled = false
let paused = false
const nativeFrame = typeof scope.requestAnimationFrame === 'function'
const requestNative = nativeFrame ? scope.requestAnimationFrame.bind(scope) : null

function rememberTransform() {
  lastTransform = ctx2d ? ctx2d.getTransform() : null
}

function contextWasReset() {
  if (!ctx2d || !lastTransform) return false
  const now = ctx2d.getTransform()
  const was = lastTransform
  return (
    now.a !== was.a ||
    now.b !== was.b ||
    now.c !== was.c ||
    now.d !== was.d ||
    now.e !== was.e ||
    now.f !== was.f
  )
}

function remeasure() {
  lastTransform = null
  scope.dispatchEvent(new Event('resize'))
}

function tick() {
  scheduled = false
  if (paused || failed) return
  if (contextWasReset()) remeasure()
  const run = queue
  queue = []
  const t = performance.now()
  for (const [, cb] of run) {
    try {
      cb(t)
    } catch (e) {
      fail(e)
      return
    }
  }
  rememberTransform()
  schedule()
}

function schedule() {
  if (scheduled || paused || failed || queue.length === 0) return
  scheduled = true
  if (requestNative) requestNative(tick)
  else setTimeout(tick, 16)
}

scope.requestAnimationFrame = (cb: FrameRequestCallback) => {
  nextId += 1
  queue.push([nextId, cb])
  schedule()
  return nextId
}
scope.cancelAnimationFrame = (id: number) => {
  queue = queue.filter(([i]) => i !== id)
}

// ─── Page globals ────────────────────────────────────────────────────────────

const define = (target: object, key: string, get: () => unknown) =>
  Object.defineProperty(target, key, { get, configurable: true })

scope.window = scope
define(scope, 'devicePixelRatio', () => size.dpr)
define(scope, 'innerWidth', () => size.w)
define(scope, 'innerHeight', () => size.h)
scope.matchMedia = (query: string) => ({
  matches: reducedMotion && /prefers-reduced-motion:\s*reduce/.test(query),
  media: query,
  addEventListener() {},
  removeEventListener() {},
  addListener() {},
  removeListener() {},
})
scope.document = {
  createElement(tag: string) {
    if (String(tag).toLowerCase() !== 'canvas') {
      throw new Error(`a wallpaper scene can only create canvases, not <${tag}>`)
    }
    return new OffscreenCanvas(300, 150)
  },
}

// ─── Messages ────────────────────────────────────────────────────────────────

function start(msg: Extract<ToWorker, { type: 'start' }>) {
  size = msg.size
  reducedMotion = msg.reducedMotion
  const canvas = msg.canvas
  define(canvas, 'clientWidth', () => size.w)
  define(canvas, 'clientHeight', () => size.h)
  ;(canvas as unknown as Record<string, unknown>).getBoundingClientRect = () => ({
    x: 0,
    y: 0,
    left: 0,
    top: 0,
    right: size.w,
    bottom: size.h,
    width: size.w,
    height: size.h,
  })

  const getContext = canvas.getContext.bind(canvas) as (type: string, options?: unknown) => unknown
  ;(canvas as unknown as Record<string, unknown>).getContext = (
    type: string,
    options?: unknown,
  ) => {
    const context = getContext(type, options)
    if (type === '2d' && context) ctx2d = context as OffscreenCanvasRenderingContext2D
    return context
  }
  canvas.addEventListener('contextrestored', remeasure)

  const module: { exports: unknown } = { exports: {} }
  new Function('module', 'exports', msg.code)(module, module.exports)
  const exported = module.exports as ((c: unknown) => unknown) | { default?: unknown }
  const scene = typeof exported === 'function' ? exported : exported?.default
  if (typeof scene !== 'function')
    throw new Error('module.exports is not a function')
    // Its stop function is not needed: the desktop terminates the worker instead.
  ;(scene as (c: unknown) => unknown)(canvas)
  rememberTransform()
}

scope.addEventListener('message', (e) => {
  if (failed) return
  const msg = (e as MessageEvent<ToWorker>).data
  try {
    if (msg.type === 'start') start(msg)
    else if (msg.type === 'resize') {
      size = msg.size
      scope.dispatchEvent(new Event('resize'))
      rememberTransform()
    } else if (msg.type === 'pause') {
      paused = msg.paused
      schedule()
    }
  } catch (err) {
    fail(err)
  }
})

// A heartbeat the desktop watches: a scene stuck in a loop stops sending it.
setInterval(() => {
  if (!failed) post({ type: 'alive' })
}, 1000)
