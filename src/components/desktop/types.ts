export interface AppItem {
  id: string
  name: string
  description: string
  icon: string
  /** Contents of icon.svg, drawn instead of `icon` when valid. */
  iconSvg?: string | null
  version: string
  enabled: boolean
  /** Git repo it was installed from (`nonladesk import user/repo`); none for local apps. */
  source?: string | null
  /** Installed as its own macOS app: opening it launches that app. */
  standalone?: boolean
}
