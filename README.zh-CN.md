# nsh-platform-rokid

[English](README.md)

在 **Rokid 眼镜**上运行 [Native Shell](https://github.com/longbridge/nsh)（NSH）应用，以 AIUI 智能体页面的形式。

![aix preview 中的计数器示例：方向键移动焦点框，Enter 点击](docs/counter-preview.png)

> **社区平台，不是 NSH 官方平台。** 它只基于 NSH 公开的平台扩展能力构建，不在 NSH 仓库里，派生自
> [nsh-platform-miniprogram](https://github.com/huacnlee/nsh-platform-miniprogram)（Apache-2.0）。NSH 不发布、不测试也不支持它。
> 问题和 PR 请提到这里，而不是 `longbridge/nsh`。

## 使用

本平台是一个[平台 nshm](https://github.com/longbridge/nsh/blob/main/website/zh-CN/docs/nshm.md)。从 GitHub 加入应用（还没发布到 crates.io）：

```sh
rustup target add wasm32-unknown-unknown
npm install -g @yodaos-pkg/aix-cli           # Rokid 的 AIX CLI：检查、预览、打包、安装

cd my-app
nsh add github:JetSquirrel/nsh-platform-rokid

nsh package --target rokid --out dist        # 生成 AIUI 项目；加 --aix 同时打成 .aix
nsh run --target rokid                       # 构建并在 aix preview 中打开
nsh run --target rokid --device              # 通过 ADB 装到眼镜上并打开
```

`--target rokid` 时，`nsh` 在应用的 `.nsh/platforms/rokid` 中构建平台的二进制 `nsh-platform-rokid` 并运行它。
应用本身不链接这个平台，还是原来的 Rust 应用。装了 AIX CLI 时，`package` 会对生成的项目运行 `aix check`。

在应用中，平台是 `platform_name() == "rokid"`；`platform.os` 是 `"android"`。

### AIUI Studio

Studio 负责打包、预览和提审 AIUI 项目，但不编译 Rust。`scripts/push-aiui.sh [APP_DIR] [BRANCH]` 打包一个应用（默认
`examples/counter`），把生成的项目（含编译好的模块）推到本仓库的一个分支（默认 `aiui`）。在 Studio 中：新建智能体 → GitHub 导入，
选这个分支，目录填 `/`。

## 工作原理

![架构](docs/architecture.svg)

分层和 NSH 自己的一样。构建时，应用、NSH 引擎和本平台的后端编译成一个 WebAssembly 模块。眼镜上，引擎在这个模块里运行应用的组件、
响应式图和每次 commit（文本、布局、diff）；本平台把每次 commit 的 MountBatch 编码成 JSON 操作，由一个很小的 JS 运行时画成 AIUI
页面。按键作为事件回到引擎。

```
src/                    后端，编进应用的模块
  lib.rs                Runtime：启动并驱动引擎，送回按键、滚动和尺寸变化
  encode.rs             每个 MountBatch → JSON 操作（["c", 2, "view"]、["f", 2, 0, 0, 100, 40]……）
  text.rs               基于 Ink Canvas measureText 的 TextEngine；在引擎一侧断行
  effects.rs            阴影、渐变、滤镜、变换、过渡 → CSS
  anim.rs               NSH 的动画图，随页面的帧推进；绑定的值以内联 CSS 输出
  canvas.rs             canvas 的绘制 → 2D context 调用
  ffi.rs                模块的导出（nsh_mp_*）和导入（nsh_mp.*、nsh.*）
src/cli/                nshm 的二进制：package / run / dev
runtime/
  nsh/nsh-rokid.js      加载 app.wasm，运行定时器和帧，分发事件，移动焦点框
  nsh/tree.js           视图树（普通对象）
  pages/index           页面；模板是生成的：多层嵌套 ink:for，每个视图放在自己的 frame 上
```

### AIUI 带来的变化

在 `aix preview` 模拟器（Ink 运行时 0.22.0）中测试，细节见 [docs/p0-findings.md](docs/p0-findings.md)。

| AIUI | 平台的做法 |
|---|---|
| 组件不能引用自己（`aix check` AIX032） | 页面模板用嵌套 `ink:for` 遍历普通视图来画整棵树，默认 24 层（`--depth N`） |
| 按数组下标路径 `setData` 不重绘 | 每一轮把页面的整棵视图树用一次 `setData` 送过去 |
| 点到文字时 `catchtap` 常丢事件 | 每层用冒泡的 `bindtap` + `data-id`，页面只对最内层可点的视图触发一次 |
| 眼镜没有触屏 | 方向键在可点的视图之间移动焦点框，Enter 点击 |
| JS 跑在 QuickJS 上 | 布局和断行留在 WebAssembly 里，JS 只应用操作、转发按键 |

## 状态

- 能跑：用 `nsh package --target rokid` 打包的 `examples/counter`，在 `aix preview` 中能显示、焦点框能移动、Enter 能计数。
- 还没在眼镜上试过。以上结论都来自模拟器。
- 只支持用 **Rust** 写的应用。TSX 应用需要把 QuickJS 编进模块，本平台暂未做。
- canvas 暂时画不出东西：AIUI 的 canvas 没有 `toDataURL`。
- 后端沿用了 nsh-platform-miniprogram 能画的内容（视图及样式、文本、图片、滚动视图、输入框、动画、导航栈、模态框），
  除计数器外都还没在 AIUI 上验证。

计数器的模块是 3.1 MB，以 `opt-level = "z"`、fat LTO 和 `panic = "abort"` 构建，只链接应用自己的 UI set。

## 跟随 NSH

本平台针对某个 NSH 版本构建：挂载条目、文本引擎和事件是 NSH 的协议，会随每次发布扩展。在 WebAssembly 中，NSH 的 crate 会从宿主
导入几个函数（`nsh.now_ms`、`nsh.date_now_ms`、`nsh.local_offset`），新版 NSH 需要运行时未提供的导入时，`package` 会报错。

本仓库跟随 NSH nightly：NSH 的 crate 取自 `longbridge/nsh` 的 `main`（`Cargo.toml`），即 nightly 版 `nsh` 的构建来源；CI 用
nightly 版 `nsh` 打包示例。

## 开发

```sh
cargo test                                   # 后端（在 LocalEngine 上运行的计数器）和 CLI
node --test 'runtime/test/*.test.js'         # 运行时的视图树

# 完整应用：打包计数器，再在 Node 上通过真实运行时运行它的真实模块
# （先把本仓库的平台二进制装到 PATH；--target rokid 时 nsh 会运行它）
cargo install --path . --locked
nsh package examples/counter --target rokid --out /tmp/rokid-counter
NSH_ROKID_PROJECT=/tmp/rokid-counter node --test 'runtime/test/*.test.js'
aix preview /tmp/rokid-counter               # 看一眼
```

设置 `NSH_ROKID_SOURCE=<checkout>` 后，CLI 会基于本仓库的本地 checkout 构建 runner。

## 许可证

Apache-2.0。派生自 [@huacnlee](https://github.com/huacnlee) 的 nsh-platform-miniprogram，同为 Apache-2.0。
