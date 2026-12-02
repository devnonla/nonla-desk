import { OverlayScroll } from 'devnonla-ui'
import type React from 'react'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { ChevronLeft } from '@/components/ui/icons'
import { api } from '@/lib/api'
import { useMiniAppChanges } from '../../hooks/useMiniAppChanges'
import { buildFrontendContext, evaluateComponent, loadModulesFor } from '../../lib/miniapp-helpers'
import { AppIcon } from '../desktop/AppIcon'
import { DesktopClock } from '../desktop/DesktopClock'
import { iconButtonClass, labelClass, plateClass } from '../desktop/DesktopIcon'
import { Wallpaper } from '../desktop/Wallpaper'

// ─── Mini App Panel Renderer ─────────────────────────────────────────────────

function MiniAppPanelView({ appId, panelCode }: { appId: string; panelCode: string }) {
  const ctxRef = useRef<ReturnType<typeof buildFrontendContext> | null>(null)
  const [PanelComp, setPanelComp] = useState<React.ComponentType<any> | null>(null)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    let cancelled = false
    ;(async () => {
      try {
        const modules = await loadModulesFor(panelCode)
        if (cancelled) return
        const ctx = buildFrontendContext(appId)
        ctxRef.current = ctx
        const Comp = evaluateComponent(panelCode, ctx, modules)
        if (Comp) {
          setPanelComp(() => Comp)
        } else {
          setError('Panel returned no component')
        }
      } catch (e: any) {
        if (!cancelled) setError(e.message || 'Failed to load panel')
      }
    })()
    return () => {
      cancelled = true
    }
  }, [appId, panelCode])

  if (error) {
    return <div className="p-3 text-xs text-red-400">Panel error: {error}</div>
  }

  if (!PanelComp || !ctxRef.current) {
    return <div className="p-3 text-xs text-(--color-mute)">Loading...</div>
  }

  return <PanelComp ctx={ctxRef.current} />
}

// ─── Types ───────────────────────────────────────────────────────────────────

interface TrayTool {
  id: string
  label: string
  icon: React.ReactNode
  iconName: string
  iconSvg: string | null
}

interface MiniAppPanelInfo {
  id: string
  name: string
  icon: string
  iconSvg: string | null
  panelCode: string
}

// ─── Main Component ──────────────────────────────────────────────────────────

export default function TrayPanel() {
  const [activeTool, setActiveTool] = useState<string | null>(null)
  const [miniAppPanels, setMiniAppPanels] = useState<MiniAppPanelInfo[]>([])
  // Inside a native app's own menu bar icon: its panel only. undefined = not known yet.
  const [soloId, setSoloId] = useState<string | null | undefined>(undefined)
  // The panel window is hidden most of the time: a wallpaper scene draws only while it shows.
  const [visible, setVisible] = useState(false)

  useEffect(() => {
    void api.soloAppId().then(setSoloId)
  }, [])

  // Load mini apps with panel code
  const loadPanels = useCallback(async () => {
    if (soloId === undefined) return
    try {
      const list = await api.listMiniApps()
      if (!list) return
      // Apps installed as native apps show their panel in their own menu bar icon.
      const withPanels = list.filter((a: any) =>
        soloId
          ? a.id === soloId && a.enabled && a.hasPanel
          : a.enabled && a.hasPanel && !a.standalone,
      )
      if (withPanels.length === 0) {
        setMiniAppPanels([])
        return
      }
      // Fetch full data for each to get panelCode
      const details = await Promise.all(withPanels.map((a: any) => api.getMiniApp(a.id)))
      setMiniAppPanels(
        details
          .filter((d: any) => d?.panelCode)
          .map((d: any) => ({
            id: d.id,
            name: d.name,
            icon: d.icon,
            iconSvg: d.iconSvg,
            panelCode: d.panelCode,
          })),
      )
    } catch {
      // silently fail
    }
  }, [soloId])

  useEffect(() => {
    loadPanels()
  }, [loadPanels])

  // A native app has one panel: show it straight away.
  useEffect(() => {
    if (soloId && miniAppPanels.some((a) => a.id === soloId)) setActiveTool(soloId)
  }, [soloId, miniAppPanels])

  useMiniAppChanges((event) => {
    void loadPanels()
    if (!activeTool || soloId) return
    if (event.id === activeTool && (event.action === 'deleted' || event.enabled === false)) {
      setActiveTool(null)
    }
  })

  // Reload when tray becomes visible (so toggle changes in main window are reflected instantly)
  useEffect(() => {
    const cleanup = api.onTrayVisibilityChange((shown: boolean) => {
      setVisible(shown)
      if (shown) {
        loadPanels()
      }
    })
    return () => cleanup?.()
  }, [loadPanels])

  // Build tool list from mini apps with panels
  const allTools: TrayTool[] = useMemo(() => {
    return miniAppPanels.map((app) => {
      return {
        id: app.id,
        label: app.name,
        icon: <AppIcon name={app.icon} svg={app.iconSvg} size={16} />,
        iconName: app.icon,
        iconSvg: app.iconSvg,
      }
    })
  }, [miniAppPanels])

  const activeLabel = activeTool ? allTools.find((t) => t.id === activeTool)?.label : null

  // Render content for active tool
  const renderContent = useCallback(() => {
    if (!activeTool) return null
    const app = miniAppPanels.find((a) => a.id === activeTool)
    if (app) {
      return <MiniAppPanelView appId={app.id} panelCode={app.panelCode} />
    }
    return <div className="p-3 text-xs text-(--color-mute)">Tool not found</div>
  }, [activeTool, miniAppPanels])

  // macOS-style overlay scroll thumb: one crisp translucent pill with a hairline rim for contrast,
  // no blur (it is OverlayScroll's aria-hidden child; its fill comes from --nonla-scrollbar-*).
  const thumb = '[--nonla-scrollbar-size:6px]'
  // On the light sheet: a dark pill with a light rim.
  const thumbOnLight = `${thumb} [--nonla-scrollbar-thumb:rgba(0,0,0,0.32)] [--nonla-scrollbar-thumb-hover:rgba(0,0,0,0.48)] *:aria-hidden:shadow-[0_0_0_0.5px_rgba(255,255,255,0.6)]`
  // On the dark glass: a light pill with a dark rim.
  const thumbOnGlass = `${thumb} [--nonla-scrollbar-thumb:rgba(255,255,255,0.6)] [--nonla-scrollbar-thumb-hover:rgba(255,255,255,0.8)] *:aria-hidden:shadow-[0_0_0_0.5px_rgba(0,0,0,0.25)]`

  const headerText = 'text-[12px] font-semibold text-white [text-shadow:0_1px_2px_rgba(0,0,0,0.5)]'

  return (
    // The window is transparent over native glass (shell.rs, 16pt corners, which also shapes the
    // system shadow); the desktop's wallpaper covers it, in the same corners.
    <div className="w-full h-full font-sans bg-transparent">
      <div className="relative size-full rounded-2xl overflow-hidden flex flex-col">
        <Wallpaper panel paused={!visible} />

        {/* Header: no bar, just the title over the wallpaper. The list needs none. */}
        {(soloId || activeTool) && (
          <div className="relative z-10 h-9 shrink-0 px-3 flex items-center">
            {soloId ? (
              <div className={`flex items-center gap-2 select-none ${headerText}`}>
                {allTools[0]?.icon}
                <span>{activeLabel}</span>
              </div>
            ) : (
              <button
                type="button"
                className={`flex items-center gap-1.5 cursor-pointer select-none border-none bg-transparent p-0 transition-opacity duration-150 hover:opacity-80 ${headerText}`}
                onClick={() => setActiveTool(null)}
              >
                <ChevronLeft size={12} />
                <span>{activeLabel}</span>
              </button>
            )}
          </div>
        )}

        {activeTool ? (
          // A mini app's panel fills the rest edge to edge, on a light sheet: it is drawn for a light
          // background. The sheet scrolls itself, with an overlay thumb that shows on hover or while
          // scrolling and takes no width from the app.
          <OverlayScroll
            className={`z-10 flex-1 bg-(--color-canvas) border-t border-(--color-hairline) ${thumbOnLight}`}
          >
            {renderContent()}
          </OverlayScroll>
        ) : (
          <OverlayScroll className={`z-10 flex-1 ${thumbOnGlass}`}>
            {allTools.length === 0 ? (
              <DesktopClock compact />
            ) : (
              // Icons like on the desktop.
              <div className="grid grid-cols-3 content-start gap-y-2 px-2 py-3">
                {allTools.map((tool) => (
                  <button
                    key={tool.id}
                    type="button"
                    title={tool.label}
                    className={`${iconButtonClass} justify-self-center`}
                    onClick={() => setActiveTool(tool.id)}
                  >
                    <span className={plateClass(Boolean(tool.iconSvg))}>
                      <AppIcon
                        name={tool.iconName}
                        svg={tool.iconSvg}
                        size={tool.iconSvg ? 48 : 28}
                      />
                    </span>
                    <span className={labelClass(false)}>{tool.label}</span>
                  </button>
                ))}
              </div>
            )}
          </OverlayScroll>
        )}
      </div>
    </div>
  )
}
