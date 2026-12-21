# Counter

An NSH app written in Rust (`src/lib.rs`; `nsh.json` names the root, `"root": "App"`), packaged as a Rokid AIUI
agent:

```sh
nsh package examples/counter --target rokid --out /tmp/rokid-counter
nsh run examples/counter --target rokid    # opens it in `aix preview`
```

On the glasses, the arrow keys move the focus ring onto the button and Enter presses it.

The same app runs on NSH's own platforms too (`nsh run`, `cargo run`).
