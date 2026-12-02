import { Button, Paragraph, Tabs } from 'devnonla-ui'
import { useCallback, useEffect, useState } from 'react'
import { api, type Wallpaper, type WallpaperItem, type WallpaperList } from '@/lib/api'
import { BuiltinWallpaper, SceneCanvas } from '../desktop/Wallpaper'
import { confirm } from '../ui/ConfirmDialog'
import { AlertTriangle, Check, Trash2, Upload } from '../ui/icons'
import { toast } from '../ui/Toast'

const message = (e: unknown) => (e instanceof Error ? e.message : String(e))

type Target = 'desktop' | 'panel'

/** The menu bar panel window's size (`create_tray_panel` in shell.rs). */
const PANEL_SIZE = { w: 380, h: 520 }

/** Where a preview is laid out: the desktop's size or the panel's, so it looks like the real one. */
function targetSize(target: Target) {
  if (target === 'panel') return PANEL_SIZE
  return { w: Math.max(640, window.innerWidth), h: Math.max(400, window.innerHeight) }
}

/** A small still of one wallpaper. `version` bumps when its file changed. */
function Preview({ id, version, target }: { id: string; version: number; target: Target }) {
  const [value, setValue] = useState<Wallpaper>(null)
  const [error, setError] = useState<string | null>(null)
  const logical = targetSize(target)
  const onError = useCallback((m: string) => setError(m), [])

  // biome-ignore lint/correctness/useExhaustiveDependencies: `version` reloads an edited file
  useEffect(() => {
    let cancelled = false
    setError(null)
    api
      .getWallpaper(id)
      .then((v) => !cancelled && setValue(v))
      .catch((e) => !cancelled && setError(message(e)))
    return () => {
      cancelled = true
    }
  }, [id, version])

  if (error) {
    return (
      <div
        title={error}
        className="absolute inset-0 flex flex-col items-center justify-center gap-1 bg-(--color-error)/5 px-3 text-center text-[11px] text-(--color-error)"
      >
        <AlertTriangle size={14} />
        <span className="line-clamp-2">{error}</span>
      </div>
    )
  }
  if (!value) return null
  if (value.type === 'scene') {
    return (
      <SceneCanvas
        key={`${target}:${value.code}`}
        code={value.code}
        onError={onError}
        still
        logical={logical}
      />
    )
  }
  return (
    <img
      src={value.src}
      alt=""
      draggable={false}
      onError={() => setError('the image cannot be shown')}
      className="absolute inset-0 size-full object-cover pointer-events-none select-none"
    />
  )
}

function Card({
  label,
  detail,
  active,
  target,
  onUse,
  onRemove,
  children,
}: {
  label: string
  detail: string
  active: boolean
  target: Target
  onUse: () => void
  onRemove?: () => void
  children: React.ReactNode
}) {
  const size = targetSize(target)
  const aspect = size.w / size.h
  return (
    <div className="group flex flex-col gap-1.5 min-w-0">
      <div className="relative">
        <button
          type="button"
          title={active ? `${label} (in use)` : `Use ${label}`}
          aria-pressed={active}
          onClick={onUse}
          style={{ aspectRatio: aspect }}
          className={`relative block w-full overflow-hidden rounded-lg border-none p-0 cursor-pointer bg-(--color-hairline) outline-offset-2 ${
            active
              ? 'outline-2 outline-(--color-primary)'
              : 'outline-1 outline-black/10 hover:outline-black/25'
          }`}
        >
          {children}
          {active && (
            <span className="absolute right-1.5 top-1.5 flex size-5 items-center justify-center rounded-full bg-(--color-primary) text-white shadow-[0_1px_3px_rgba(0,0,0,0.3)]">
              <Check size={12} />
            </span>
          )}
        </button>
        {onRemove && (
          <button
            type="button"
            title={`Delete ${label}`}
            aria-label={`Delete ${label}`}
            onClick={onRemove}
            className="absolute left-1.5 top-1.5 flex size-6 items-center justify-center rounded-md border-none cursor-pointer bg-black/45 text-white opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100 hover:bg-black/65"
          >
            <Trash2 size={12} />
          </button>
        )}
      </div>
      <div className="flex items-baseline justify-between gap-2 px-0.5 min-w-0">
        <span className="truncate text-[12px] font-medium text-(--color-ink)">{label}</span>
        <span className="shrink-0 text-[11px] text-(--color-mute)">{detail}</span>
      </div>
    </div>
  )
}

/** The wallpapers (scenes in the database, images as files): pick the one in use, add or delete them. */
export default function WallpapersWindow() {
  const [list, setList] = useState<WallpaperList | null>(null)
  const [versions, setVersions] = useState<Record<string, number>>({})
  const [adding, setAdding] = useState(false)
  const [target, setTarget] = useState<Target>('desktop')

  const load = useCallback(() => {
    api
      .listWallpapers()
      .then(setList)
      .catch((e) => toast.error(`Could not list wallpapers: ${message(e)}`))
  }, [])

  useEffect(() => {
    load()
    return api.onWallpaperChanged(({ id }) => {
      if (id) setVersions((v) => ({ ...v, [id]: (v[id] ?? 0) + 1 }))
      load()
    })
  }, [load])

  const use = async (id: string) => {
    try {
      setList(await api.activateWallpaper(id, target === 'panel'))
    } catch (e) {
      toast.error(message(e))
    }
  }

  const add = async () => {
    setAdding(true)
    try {
      const item = await api.addWallpaper()
      if (item) toast.success(`Added "${item.id}"`)
    } catch (e) {
      toast.error(message(e))
    } finally {
      setAdding(false)
    }
  }

  const remove = (w: WallpaperItem) =>
    confirm({
      title: `Delete "${w.id}"?`,
      content: w.active
        ? 'It is in use: the desktop goes back to the built-in artwork.'
        : w.panel
          ? 'It is in use in the menu bar panel: the panel goes back to the desktop’s wallpaper.'
          : w.type === 'image'
            ? 'Its file is deleted.'
            : 'Its code is deleted.',
      okText: 'Delete',
      okButtonProps: { danger: true },
      onOk: async () => {
        try {
          setList(await api.removeWallpaper(w.id))
        } catch (e) {
          toast.error(message(e))
        }
      },
    })

  return (
    <div className="h-full overflow-y-auto bg-card">
      <div className="mx-auto max-w-4xl px-6 py-6 flex flex-col gap-5">
        <div className="flex items-start justify-between gap-4">
          <Paragraph className="m-0! text-[13px] text-(--color-mute)">
            Click one to use it. Ask your coding agent for a new one, an image or an animated scene:{' '}
            <code className="text-[12px]">nonladesk guide wallpaper</code>.
          </Paragraph>
          <Button onClick={add} loading={adding} icon={<Upload size={14} />}>
            Add…
          </Button>
        </div>

        <Tabs
          items={[
            { key: 'desktop', label: 'Desktop' },
            { key: 'panel', label: 'Menu bar panel' },
          ]}
          activeKey={target}
          onChange={(k) => setTarget(k as Target)}
          aria-label="Wallpaper for"
        />

        <div
          className={`grid gap-x-4 gap-y-5 ${
            target === 'panel'
              ? 'grid-cols-[repeat(auto-fill,minmax(130px,1fr))]'
              : 'grid-cols-[repeat(auto-fill,minmax(200px,1fr))]'
          }`}
        >
          {target === 'panel' && (
            <Card
              label="Same as desktop"
              detail="follows"
              active={Boolean(list) && list?.panel === null}
              target={target}
              onUse={() => use('desktop')}
            >
              {list?.active ? (
                <Preview id={list.active} version={versions[list.active] ?? 0} target={target} />
              ) : (
                <BuiltinWallpaper />
              )}
            </Card>
          )}
          <Card
            label="Default"
            detail="built-in"
            active={
              Boolean(list) && (target === 'panel' ? list?.panel === 'default' : !list?.active)
            }
            target={target}
            onUse={() => use('default')}
          >
            <BuiltinWallpaper />
          </Card>
          {list?.items.map((w) => (
            <Card
              key={w.id}
              label={w.id}
              detail={w.type}
              active={target === 'panel' ? list.panel === w.id : w.active}
              target={target}
              onUse={() => use(w.id)}
              onRemove={() => remove(w)}
            >
              <Preview id={w.id} version={versions[w.id] ?? 0} target={target} />
            </Card>
          ))}
        </div>
      </div>
    </div>
  )
}
