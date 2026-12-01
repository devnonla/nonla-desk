/** A git URL as people write it: `https://github.com/me/app.git` → `me/app`. Mirrors `source::short`. */
export function repoLabel(url: string) {
  const s = url
    .trim()
    .replace(/^(https?|ssh|git):\/\//, '')
    .replace(/^git@([^:/]+):/, '$1/')
    .replace(/^git@/, '')
    .replace(/\/+$/, '')
    .replace(/\.git$/, '')
  return s.toLowerCase().startsWith('github.com/') ? s.slice('github.com/'.length) : s
}
