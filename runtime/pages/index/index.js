// A page of the NSH app. The first shows NSH's root view and starts the
// app (`nsh/nsh-rokid.js`), which keeps `v` (the views it draws) up to
// date; each screen the app pushes over a stack's first opens this page
// again with the screen's id (`?screen=`), so the glasses' back key goes
// back from it.
//
// Glasses have no touch: ArrowUp / ArrowDown move a focus ring over the
// views that take presses (in drawing order) and Enter presses the one it
// is on. Taps (the web preview's mouse) press views directly.
import { start, running } from '../../nsh/nsh-rokid.js'

/** `tailwind::state` bits (`tree.js`). */
const STATE_PRESSED = 1
const STATE_FOCUSED = 4

export default {
  data: { v: { id: 0, c: [] }, ring: null },

  onLoad(query) {
    this.focus = null
    if (query && query.screen) {
      this.screen = Number(query.screen)
      this.app = running()
      if (this.app) this.app.attach(this, this.screen)
      return
    }
    start(this)
      .then((app) => {
        this.app = app
      })
      .catch((error) => console.error('nsh: the app did not start: ' + (error && (error.stack || error.message || error))))
  },

  onUnload() {
    if (!this.app) return
    if (this.screen != null) this.app.detach(this.screen)
    else this.app.stop()
  },

  // Taps bubble from the view hit to its ancestors (`bindtap`: AIUI drops
  // `catchtap`s that land on a view's text); the first view that takes
  // presses handles it, as NSH's innermost pressable does. AIUI dispatches
  // synchronously, so an event is done by the next microtask.
  onTap(e) {
    this.once(e, 'onPress')
  },

  onLongPress(e) {
    this.once(e, 'onLongPress')
  },

  once(e, name) {
    if (this.handling === e.type) return
    this.handling = e.type
    Promise.resolve().then(() => (this.handling = null))
    const id = Number(e.currentTarget.dataset.id)
    if (this.app && id) this.app.event(id, name)
  },

  /** Moves the focus ring `step` views on (-1: back), wrapping around. */
  move(step) {
    const list = this.app.focusables(this)
    if (list.length === 0) return this.place(null)
    const at = this.focus == null ? -1 : list.findIndex((f) => f.id === this.focus)
    const next = at < 0 ? (step > 0 ? 0 : list.length - 1) : (at + step + list.length) % list.length
    this.place(list[next])
  },

  /** Puts the focus ring on `target` (`{ id, x, y, w, h }`) or takes it away. */
  place(target) {
    const old = this.focus
    this.focus = target ? target.id : null
    if (old != null && old !== this.focus) this.app.state(old, STATE_FOCUSED, false)
    if (this.focus != null && old !== this.focus) this.app.state(this.focus, STATE_FOCUSED, true)
    this.setData({ ring: target ? { x: target.x - 3, y: target.y - 3, w: target.w + 6, h: target.h + 6 } : null })
  },

  press() {
    const list = this.app.focusables(this)
    const target = list.find((f) => f.id === this.focus)
    if (!target) return this.move(1)
    // The ring follows the view if a commit moved it.
    this.place(target)
    const id = target.id
    this.app.state(id, STATE_PRESSED, true)
    setTimeout(() => this.app && this.app.state(id, STATE_PRESSED, false), 120)
    this.app.event(id, 'onPress')
  },

  onKeyDown(event) {
    if (!this.app) return
    const code = event.code
    if (code !== 'ArrowDown' && code !== 'ArrowUp' && code !== 'Enter') return
    if (this.app.focusables(this).length === 0) return
    event.preventDefault()
  },

  onKeyUp(event) {
    if (!this.app) return
    const code = event.code
    if (code !== 'ArrowDown' && code !== 'ArrowUp' && code !== 'Enter') return
    // Nothing to press: the host's own keys (scrolling the page).
    if (this.app.focusables(this).length === 0) return
    event.preventDefault()
    if (code === 'ArrowDown') this.move(1)
    else if (code === 'ArrowUp') this.move(-1)
    else this.press()
  },
}
