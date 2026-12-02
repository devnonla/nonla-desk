import React, { useCallback, useEffect, useRef, useState } from 'react'
import desktopBackground from '@/assets/desktop-bg.jpg'
import { api, type Wallpaper as WallpaperValue } from '@/lib/api'
import type { FromWorker, ToWorker } from '@/lib/wallpaper-worker'
import { toast } from '../ui/Toast'

/** No heartbeat from the scene's worker for this long: it is stuck, stop it. */
const STUCK_MS = 5000

export function BuiltinWallpaper() {
  return (
    <img
      src={desktopBackground}
      alt=""
      draggable={false}
      className="absolute inset-0 size-full object-cover object-center pointer-events-none select-none"
    />
  )
}

interface SceneProps {
  code: string
  onError: (message: string) => void
  /** One still frame: the scene is told the user prefers reduced motion (previews). */
  still?: boolean
  /** Lay the scene out at this size and scale it down to the element (previews). */
  logical?: { w: number; h: number }
  /** No frames and no watchdog while true (the menu bar panel while it is hidden). */
  paused?: boolean
}

/**
 * A canvas scene, run in a worker (`lib/wallpaper-worker.ts`) on an OffscreenCanvas: whatever the
 * script does, the desktop's thread stays free. Errors, a stuck loop or a missing API end in
 * `onError`. The canvas is made per run: one can be handed to a worker only once.
 */
export function SceneCanvas({ code, onError, still = false, logical, paused = false }: SceneProps) {
  const ref = useRef<HTMLDivElement>(null)
  const pausedRef = useRef(paused)
  // Set by the running scene: tells its worker whether to draw.
  const syncPause = useRef<() => void>(() => {})
  const logicalW = logical?.w
  const logicalH = logical?.h

  useEffect(() => {
    const host = ref.current
    if (!host) return
    const canvas = document.createElement('canvas')
    canvas.className = 'absolute inset-0 size-full'
    if (typeof canvas.transferControlToOffscreen !== 'function') {
      onError('this system cannot draw canvas scenes (no OffscreenCanvas)')
      return
    }
    host.appendChild(canvas)

    let done = false
    let worker: Worker | null = null
    let watchdog = 0
    let lastAlive = performance.now()
    const cleanups: (() => void)[] = [() => canvas.remove()]

    const stop = () => {
      if (done) return
      done = true
      window.clearInterval(watchdog)
      worker?.terminate()
      for (const c of cleanups) c()
    }
    const fail = (message: string) => {
      if (done) return
      stop()
      onError(message)
    }
    const send = (msg: ToWorker, transfer: Transferable[] = []) => {
      try {
        worker?.postMessage(msg, transfer)
      } catch (e) {
        fail(e instanceof Error ? e.message : String(e))
      }
    }
    const size = () => {
      const w = Math.max(1, canvas.clientWidth)
      const h = Math.max(1, canvas.clientHeight)
      const dpr = Math.min(window.devicePixelRatio || 1, 2)
      if (!logicalW || !logicalH) return { w, h, dpr }
      return { w: logicalW, h: logicalH, dpr: (w / logicalW) * dpr }
    }

    try {
      worker = new Worker(new URL('../../lib/wallpaper-worker.ts', import.meta.url), {
        type: 'module',
      })
      worker.onmessage = (e: MessageEvent<FromWorker>) => {
        if (e.data.type === 'alive') lastAlive = performance.now()
        else if (e.data.type === 'error') fail(e.data.message)
      }
      worker.onerror = (e) => {
        e.preventDefault()
        fail(e.message || 'the scene crashed')
      }
      const offscreen = canvas.transferControlToOffscreen()
      const reducedMotion = still || window.matchMedia('(prefers-reduced-motion: reduce)').matches
      send({ type: 'start', code, canvas: offscreen, size: size(), reducedMotion }, [offscreen])
    } catch (e) {
      fail(e instanceof Error ? e.message : String(e))
      return stop
    }

    const observer = new ResizeObserver(() => send({ type: 'resize', size: size() }))
    observer.observe(canvas)
    cleanups.push(() => observer.disconnect())

    // Hidden or paused: no frames. Timers may be throttled then, so the watchdog restarts on return.
    const isPaused = () => document.hidden || pausedRef.current
    syncPause.current = () => {
      lastAlive = performance.now()
      send({ type: 'pause', paused: isPaused() })
    }
    syncPause.current()
    const onVisibility = () => syncPause.current()
    document.addEventListener('visibilitychange', onVisibility)
    cleanups.push(() => document.removeEventListener('visibilitychange', onVisibility))
    cleanups.push(() => {
      syncPause.current = () => {}
    })

    watchdog = window.setInterval(() => {
      if (!isPaused() && performance.now() - lastAlive > STUCK_MS) {
        fail('the scene stopped responding')
      }
    }, 1000)

    return stop
  }, [code, onError, still, logicalW, logicalH])

  useEffect(() => {
    pausedRef.current = paused
    syncPause.current()
  }, [paused])

  return <div ref={ref} className="absolute inset-0 pointer-events-none" />
}

/** Anything thrown while rendering the wallpaper shows the built-in artwork instead. */
class WallpaperBoundary extends React.Component<
  { children: React.ReactNode },
  { failed: boolean }
> {
  state = { failed: false }

  static getDerivedStateFromError() {
    return { failed: true }
  }

  componentDidCatch(error: Error) {
    console.error('Wallpaper failed:', error)
  }

  render() {
    return this.state.failed ? <BuiltinWallpaper /> : this.props.children
  }
}

function CustomWallpaper({ panel, paused }: { panel: boolean; paused: boolean }) {
  const [value, setValue] = useState<WallpaperValue>(null)
  const [failed, setFailed] = useState(false)

  useEffect(() => {
    const load = () =>
      void api
        .getWallpaper(undefined, panel)
        .then((v) => {
          setFailed(false)
          setValue(v)
        })
        .catch((e) => {
          console.error('Wallpaper could not be loaded:', e)
          setValue(null)
        })
    load()
    return api.onWallpaperChanged(load)
  }, [panel])

  const onSceneError = useCallback((message: string) => {
    console.error('Wallpaper scene failed:', message)
    toast.error(`Wallpaper scene failed, showing the default: ${message}`)
    setFailed(true)
  }, [])

  if (failed || !value) return <BuiltinWallpaper />
  if (value.type === 'scene') {
    return <SceneCanvas key={value.code} code={value.code} onError={onSceneError} paused={paused} />
  }
  return (
    <img
      src={value.src}
      alt=""
      draggable={false}
      onError={() => setFailed(true)}
      className="absolute inset-0 size-full object-cover object-center pointer-events-none select-none"
    />
  )
}

/**
 * The wallpaper in use (`nonladesk wallpaper use`), or the built-in artwork: the desktop's, or the
 * menu bar panel's with `panel` (its own, or the desktop's). `paused` stops a scene's frames.
 */
export function Wallpaper({
  panel = false,
  paused = false,
}: {
  panel?: boolean
  paused?: boolean
}) {
  return (
    <WallpaperBoundary>
      <CustomWallpaper panel={panel} paused={paused} />
    </WallpaperBoundary>
  )
}
