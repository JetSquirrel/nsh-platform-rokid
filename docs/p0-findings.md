# P0 feasibility findings (2026-12-19)

Tested in the `aix preview` web simulator, Ink runtime 0.22.0, CLI `@yodaos-pkg/aix-cli`.
No glasses yet: every result below still needs a device run.
Docs: https://open.rokid.com/aiui/llms.txt?version=0.21.0&lang=zh-CN

## Confirmed working

| Item | Result | Probe |
| --- | --- | --- |
| `WebAssembly.instantiate(bytes)` | works (inline bytes) | p0-api-and-component-chain |
| `fetch('/assets/x.wasm')` + instantiate | works (packaged asset) | p0-api-and-component-chain |
| `new Canvas(1,1).getContext('2d').measureText` | works, returns width | p0-api-and-component-chain |
| `window.innerWidth/innerHeight` | 480x352 in preview | p0-api-and-component-chain |
| global `wx` | exists | p0-api-and-component-chain |
| Multi-file pages (`.wxml/.wxss/.js/.json`) | works; directives are `ink:if` / `ink:for`, JS is `export default {}` (no `Page()`/`require`) | all |
| `position:absolute` + px frames + `overflow:hidden` clipping | works | p0-nested-loops |
| Nested `ink:for` over plain `<view>` in one page template | works | p0-nested-loops |
| `catchtap` + `data-id` → innermost node id | works | p0-nested-loops |
| `setData({ root: wholeTree })` | re-renders correctly | p0-nested-loops |

## Broken or forbidden

| Item | Result |
| --- | --- |
| Self-referencing component (recursive `nsh-node`) | `aix check` error AIX032 "Component reference cycle" |
| `<template name>` / `<template is>` | documented as unsupported |
| Object property on a component | arrives as a JSON string in `this.properties`; not merged into `this.data` |
| Any custom component inside `ink:for` | renders empty: no props, not even initial `data` (both `.ink` and multi-file) |
| `setData` with array-index paths (`root.c[0].t`) | callback fires, view never repaints |
| `catchtap` on a view whose text child is hit | tap is often lost; `bindtap` (bubbling) gets it every time |

## Consequences for the port

1. Drop the `nsh-node` component. Generate one page template with N nested `ink:for` levels over plain views
   (`ink:for-item` a, b, c, ...). The CLI picks N; nodes deeper than N need a fallback (flatten to absolute
   coordinates at the last level).
2. Disable `tree.js` path updates. Each MountBatch ends in `setData({ root })`. Performance on device is the
   open risk; measure tree size × frame rate on glasses.
3. Events: `bindtap` with `data-id` on each level, one page handler that acts once per tap (innermost pressable).
   No component `triggerEvent` chain.
4. `rokidHost()`: `WebAssembly.instantiate(await (await fetch(path)).arrayBuffer(), imports)`,
   `new Canvas(1,1)` for text, `window.inner*` for viewport.
5. JS runs on QuickJS (seen in preview logs). Budget WASM init and per-frame work accordingly.
