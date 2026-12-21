# nsh-platform-rokid

[中文](README.zh-CN.md)

Run [Native Shell](https://github.com/longbridge/nsh) (NSH) apps on **Rokid Glasses**, as AIUI agent pages.

![The counter example in aix preview: arrow keys move the focus ring, Enter presses](docs/counter-preview.png)

> **A community platform, not an official NSH one.** It is built only on NSH's public platform extension points,
> outside the NSH repository, and derived from
> [nsh-platform-miniprogram](https://github.com/huacnlee/nsh-platform-miniprogram) (Apache-2.0). NSH does not ship,
> test or support it. Issues and pull requests belong here, not in `longbridge/nsh`.

## Usage

The platform is a [platform nshm](https://github.com/longbridge/nsh/blob/main/website/docs/nshm.md#platform-nshm).
Add it to an app from GitHub (it is not on crates.io yet):

```sh
rustup target add wasm32-unknown-unknown
npm install -g @yodaos-pkg/aix-cli           # Rokid's AIX CLI: check, preview, pack, install

cd my-app
nsh add github:JetSquirrel/nsh-platform-rokid

nsh package --target rokid --out dist        # writes an AIUI project; --aix also packs an .aix
nsh run --target rokid                       # builds it and opens it in `aix preview`
nsh run --target rokid --device              # installs it on the glasses over ADB and opens it
```

For `--target rokid`, `nsh` builds the platform's binary `nsh-platform-rokid` in the app's `.nsh/platforms/rokid`
and runs it. The app is not linked with the platform: it stays the Rust app it was. `package` runs `aix check` on the
project when the AIX CLI is installed.

In the app, the platform is `platform_name() == "rokid"`; `platform.os` is `"android"`.

### AIUI Studio

Studio packs, previews and submits AIUI projects but does not build Rust. `scripts/push-aiui.sh [APP_DIR] [BRANCH]`
packages an app (default `examples/counter`) and pushes the project, prebuilt module included, to a branch of this
repository (default `aiui`). In Studio: 新建智能体 → GitHub 导入, that branch, directory `/`.

## How it works

![Architecture](docs/architecture.svg)

The layers are NSH's own. The build turns the app, NSH's engine and this platform's backend into one WebAssembly
module. On the glasses the engine runs the app's components, the reactive graph and each commit (text, layout,
diff) in that module; this platform turns each commit's MountBatch into JSON operations, and a small JS runtime
draws them as an AIUI page. Key presses go back to the engine as events.

```
src/                    the backend, built into the app's module
  lib.rs                Runtime: starts the engine, pumps it, sends presses, scrolls and size changes
  encode.rs             each MountBatch → JSON operations (["c", 2, "view"], ["f", 2, 0, 0, 100, 40], ...)
  text.rs               a TextEngine on Ink's Canvas measureText; lines broken on the engine's side
  effects.rs            shadows, gradients, filters, transforms, transitions as CSS
  anim.rs               NSH's animation graph, ticked on the page's frames; bound values as inline CSS
  canvas.rs             a canvas's drawing as 2D context calls
  ffi.rs                the module's exports (nsh_mp_*) and imports (nsh_mp.*, nsh.*)
src/cli/                the nshm's binary: package / run / dev
runtime/
  nsh/nsh-rokid.js      loads app.wasm, runs timers and frames, routes events, moves the focus ring
  nsh/tree.js           the views as a tree of plain objects
  pages/index           the page; its template is generated: nested ink:for loops, each view at its frame
```

### What AIUI changes

Tested in the `aix preview` simulator (Ink runtime 0.22.0); the details are in
[docs/p0-findings.md](docs/p0-findings.md).

| AIUI | What the platform does |
|---|---|
| A component cannot use itself (`aix check` AIX032) | The page's template draws the tree with nested `ink:for` loops over plain views, 24 levels by default (`--depth N`) |
| `setData` on array-index paths does not repaint | Each turn sends the page's whole view tree in one `setData` |
| `catchtap` often loses taps that hit text | Every level uses bubbling `bindtap` with `data-id`; the page acts once, on the innermost pressable view |
| The glasses have no touch | Arrow keys move a focus ring over the views that take presses; Enter presses |
| JS runs on QuickJS | Layout and line breaking stay in WebAssembly; JS only applies operations and forwards keys |

## Status

- Runs: `examples/counter` packaged with `nsh package --target rokid`, in `aix preview`: it draws, the focus ring
  moves, Enter counts.
- Not yet tried on the glasses. Everything above comes from the simulator.
- Apps written in **Rust** only. TSX apps need QuickJS built into the module, which this platform does not do yet.
- Canvases draw nothing for now: AIUI's canvas has no `toDataURL`.
- The backend carries over what nsh-platform-miniprogram renders (views and their styles, text, images, scroll views,
  inputs, animations, navigation stacks, modals). Beyond the counter, none of it has been checked on AIUI yet.

The counter's module is 3.1 MB, built with `opt-level = "z"`, fat LTO and `panic = "abort"`, linking only the app's
own UI sets.

## Following NSH

The platform is built against a version of NSH: mount items, the text engine and events are NSH's protocol and grow
with each release. On WebAssembly NSH's crates import a few functions from their host (`nsh.now_ms`,
`nsh.date_now_ms`, `nsh.local_offset`), and `package` fails when a newer NSH asks for one the runtime does not
provide.

This repository follows NSH nightly: its NSH crates come from `longbridge/nsh`'s `main` (`Cargo.toml`), the branch
the nightly `nsh` is built from, and CI packages the example with the nightly `nsh`.

## Development

```sh
cargo test                                   # the backend (a counter on a LocalEngine) and the CLI
node --test 'runtime/test/*.test.js'         # the runtime's tree

# the whole app: package the counter, then run its real module on Node through the real runtime
# (install this checkout's platform binary on PATH first; nsh runs it for --target rokid)
cargo install --path . --locked
nsh package examples/counter --target rokid --out /tmp/rokid-counter
NSH_ROKID_PROJECT=/tmp/rokid-counter node --test 'runtime/test/*.test.js'
aix preview /tmp/rokid-counter               # and see it
```

`NSH_ROKID_SOURCE=<checkout>` makes the CLI build runners on a local checkout of this repository.

## License

Apache-2.0. Derived from nsh-platform-miniprogram by [@huacnlee](https://github.com/huacnlee), also Apache-2.0.
