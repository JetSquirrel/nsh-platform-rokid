'use strict'

// The packaged app on Node, as AIUI's logic layer runs it: `nsh-rokid.js`
// loads the real module (`NSH_ROKID_PROJECT`, a project
// `nsh package --target rokid` wrote of `examples/counter`), the page is a
// stand-in that keeps the view tree `setData` sends (`v`), and presses go
// the way the page sends them: the focus ring's views
// (`focusables`), then `onPress`. Skipped without a project.

const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const { pathToFileURL } = require('node:url')

const project = process.env.NSH_ROKID_PROJECT

function fakePage() {
  const page = {
    data: { v: { id: 0, c: [] } },
    setData(update) {
      // As AIUI does: a structured copy of what was set.
      for (const [key, value] of Object.entries(update)) page.data[key] = structuredClone(value)
    },
  }
  return page
}

function host(timers) {
  return {
    instantiate: (file, imports) => WebAssembly.instantiate(fs.readFileSync(path.join(project, file)), imports),
    // 8px per character: what the layout is measured with does not matter here.
    measure: (_font, text) => [...text].length * 8,
    device: () => ({ width: 480, height: 352, pixelRatio: 1, dark: true, os: 'android' }),
    onThemeChange: () => () => {},
    onResize: () => () => {},
    now: () => performance.now(),
    setTimeout: (f, ms) => {
      const t = setTimeout(f, ms)
      timers.add(t)
      return t
    },
    clearTimeout: (t) => clearTimeout(t),
    navigateTo: async () => {},
    navigateBack: async () => {},
    setTitle() {},
    offscreenCanvas: null,
    error: (message) => assert.fail(message),
    log() {},
  }
}

/** Every text line the page shows, depth first. */
function lines(node, out = []) {
  // A line's runs share a top when they share a style's height; join
  // the runs of a row.
  if (node.t) {
    const rows = new Map()
    for (const run of node.t.runs) rows.set(run[2] + run[3] / 2, (rows.get(run[2] + run[3] / 2) || '') + run[0])
    for (const row of rows.values()) out.push(row)
  }
  for (const child of node.c || []) lines(child, out)
  return out
}

const settle = () => new Promise((resolve) => setTimeout(resolve, 50))

test('the counter renders and counts presses', { skip: !project && 'NSH_ROKID_PROJECT is not set' }, async () => {
  const { start } = await import(pathToFileURL(path.join(project, 'nsh/nsh-rokid.js')).href)
  const page = fakePage()
  const timers = new Set()
  const app = await start(page, host(timers))
  await settle()
  assert.ok(lines(page.data.v).includes('Count: 0'), JSON.stringify(lines(page.data.v)))
  // The focus ring's views: the one button, laid out by NSH inside the page.
  const [button, ...rest] = app.focusables(page)
  assert.ok(button, 'a view takes presses')
  assert.equal(rest.length, 0)
  assert.ok(button.w > 0 && button.h > 0 && button.x >= 0 && button.y >= 0, JSON.stringify(button))
  app.event(button.id, 'onPress')
  await settle()
  assert.ok(lines(page.data.v).includes('Count: 1'), JSON.stringify(lines(page.data.v)))
  app.stop()
  for (const t of timers) clearTimeout(t)
})
