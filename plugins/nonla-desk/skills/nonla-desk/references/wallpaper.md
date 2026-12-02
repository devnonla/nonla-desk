# Desktop wallpapers

The desktop and the menu bar panel each draw one wallpaper, or the built-in artwork. The panel follows the desktop unless it has its own. A wallpaper has a type:

- **scene**: a canvas script that draws (and may animate) the background. Add, remove, and edit its code.
- **image**: a png, jpg, webp or gif. Only add or remove; to change one, add the new image and remove the old one.

The user picks one in the Wallpapers window (its icon on the right edge of the desktop, right-click the desktop → Change Wallpaper…, or View → Wallpapers…); you manage them with the CLI.

```bash
nonladesk wallpaper                          # list: id, type, size; D/P mark the desktop's and the panel's
nonladesk wallpaper add lake.js [--use]      # add a scene (a .js file, up to 2 MB)
nonladesk wallpaper add photo.jpg [--id x]   # add an image (up to 25 MB)
nonladesk wallpaper code <id>                # print a scene's code
nonladesk wallpaper edit-code <id> lake.js   # full: replace a scene's whole code (or `-` / stdin)
nonladesk wallpaper edit-code <id> --old 'w * 0.74' --new 'w * 0.72'   # replace: one exact match
nonladesk wallpaper use <id>                 # use one on the desktop; `default` is the built-in artwork
nonladesk wallpaper use <id> --panel         # in the menu bar panel; `desktop` = follow the desktop
nonladesk wallpaper remove <id>              # delete one (ask the user first)
```

- `add` stores a copy (the source file can be deleted): a scene's code goes into Nonla Desk's database, an image into `~/.nonla-desk/wallpapers/<id>.<format>`. The id comes from the file name unless `--id`; an existing id is refused.
- **To change a scene**: small change → replace mode, `--old` copied exactly from `code <id>` and unique in it (`--all` for every match; nothing changes when it does not match). Large change → `nonladesk wallpaper code lake > /tmp/lake.js`, edit the file, `nonladesk wallpaper edit-code lake /tmp/lake.js`. Either way it is checked and the desktop redraws at once. Add a new scene when the user wants another variant, so the old one stays available.
- **Start from the existing ones**: `nonladesk wallpaper` lists them, `code <id>` prints a scene's code. Reuse what the user already liked (palette, layers, motion) instead of starting over.
- Don't `use` a new wallpaper without being asked; `--use` when the user asked for it now.

## A canvas scene

One plain JavaScript file (no JSX, no `import`, no `require`) that sets `module.exports` to a function. Nonla Desk calls it with a canvas that fills the desktop window, behind the icons, clock and windows. It may return a function that stops the scene (the example does, so it also works on a normal page).

The scene runs in a **Web Worker** on an `OffscreenCanvas`, so it can never freeze or crash the desktop. It has what a canvas scene needs from a page, and nothing else:

- `canvas.getContext('2d')`, `canvas.clientWidth/clientHeight`, `canvas.width/height`
- `window.devicePixelRatio`, `innerWidth/innerHeight`, `addEventListener('resize', …)`, `matchMedia('(prefers-reduced-motion: reduce)')`
- `document.createElement('canvas')` for offscreen layers (other elements throw)
- `requestAnimationFrame` / `cancelAnimationFrame` (paused while the window is hidden), timers, `performance.now()`

No DOM, no `document.body`, no images from the page, no `ctx.filter`.

```js
module.exports = function scene(canvas) {
  const ctx = canvas.getContext('2d')
  let frame = 0
  let w = 0
  let h = 0

  function size() {
    const dpr = Math.min(window.devicePixelRatio || 1, 2)
    w = canvas.clientWidth
    h = canvas.clientHeight
    canvas.width = Math.round(w * dpr)
    canvas.height = Math.round(h * dpr)
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
  }

  function draw(t) {
    const sky = ctx.createLinearGradient(0, 0, 0, h)
    sky.addColorStop(0, '#39558a')
    sky.addColorStop(1, '#fdd08a')
    ctx.fillStyle = sky
    ctx.fillRect(0, 0, w, h)
    frame = requestAnimationFrame(draw)
  }

  size()
  window.addEventListener('resize', size)
  frame = requestAnimationFrame(draw)

  return () => {
    cancelAnimationFrame(frame)
    window.removeEventListener('resize', size)
  }
}
```

Rules:

- **Size from the canvas**, not the screen: `canvas.clientWidth/clientHeight`, times the device pixel ratio capped at 2. Redo the layout on `resize`; the window is resized often.
- **Return a stop function** that cancels every `requestAnimationFrame`, timer and listener (the worker is terminated anyway, but the scene then also works on a normal page).
- **Keep it cheap.** It runs all the time behind the apps: about 30 frames per second at most, static layers painted once into offscreen canvases, no per-frame noise. Respect `matchMedia('(prefers-reduced-motion: reduce)')` with one still frame: the Wallpapers window's previews use it.
- **Fit both sizes.** The same scene fills the desktop window and the menu bar panel (380×520, narrower than 640 px): lay it out from the canvas size, with a narrow layout that keeps the sky and sun near the top.
- **Keep it calm and legible.** Icon labels and the clock are white with a soft shadow; keep the upper middle (the clock) and the left column (the icons) free of bright, busy detail. The top 44 px sit under the title bar.
- **Positions must not reshuffle** on resize: derive random-looking details from a deterministic hash of their index, never `Math.random()` per layout.
- No network and no `localStorage`: the scene only draws.

If the script throws (at start or in any frame), or stops responding for 5 seconds, the desktop stops it, shows the built-in artwork and the error. Fix it and `nonladesk wallpaper edit-code <id> FILE` again. The Wallpapers window shows a still of each one, and the error for a scene that fails. Images are recognised by their content, not their name; a damaged image also falls back to the built-in artwork.
