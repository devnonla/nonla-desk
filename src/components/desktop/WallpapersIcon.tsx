import { AppIcon } from './AppIcon'
import { iconButtonClass, labelClass, plateClass } from './DesktopIcon'

/** A framed landscape (sky, sun, two ridges) on a warm tile, in the same style as the Import icon. */
export const WALLPAPERS_ICON_SVG =
  '<svg viewBox="0 0 48 48"><defs><linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffb36b"/><stop offset="1" stop-color="#f0763c"/></linearGradient><linearGradient id="hl" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".3"/><stop offset=".55" stop-color="#fff" stop-opacity="0"/></linearGradient><linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5f79b0"/><stop offset="1" stop-color="#fbc28a"/></linearGradient><clipPath id="pic"><rect x="11" y="13" width="26" height="22" rx="3"/></clipPath></defs><rect x="3" y="3" width="42" height="42" rx="11" fill="url(#bg)"/><rect x="3" y="3" width="42" height="42" rx="11" fill="url(#hl)"/><rect x="9" y="11" width="30" height="26" rx="4.5" fill="#fff"/><g clip-path="url(#pic)"><rect x="11" y="13" width="26" height="22" fill="url(#sky)"/><circle cx="30" cy="24" r="3.6" fill="#fff3c4"/><path d="M11 30 18 22.5 23 27 27 24 37 31V35H11Z" fill="#8e7ba0"/><path d="M11 33 17 29 23 32 30 28.5 37 32.5V35H11Z" fill="#4d4a72"/></g></svg>'

interface WallpapersIconProps {
  active?: boolean
  onOpen: () => void
}

/** Desktop icon: pick the wallpaper in use, add or delete wallpapers. */
export function WallpapersIcon({ active = false, onOpen }: WallpapersIconProps) {
  return (
    <button
      type="button"
      title="Wallpapers"
      aria-label="Wallpapers"
      data-app-id="nonla-wallpapers"
      aria-current={active ? 'true' : undefined}
      onClick={onOpen}
      className={iconButtonClass}
    >
      <span className={plateClass(true)}>
        <AppIcon name="🖼️" svg={WALLPAPERS_ICON_SVG} size={48} />
      </span>
      <span className={labelClass(false)}>Wallpapers</span>
    </button>
  )
}
