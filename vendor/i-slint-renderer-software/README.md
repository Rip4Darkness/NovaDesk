# Changed for Nova Desk

Slint 1.19.1's software renderer as published on crates.io, with three changes: `transform-scale`, which the original ignores
(slint-ui/slint#6068), smooth scaling of pictures, where the original skips pixels (`smooth.rs`), and round corners of very small shapes, which the original cuts to whole pixels (`process_rectangle_impl`). The changes are in `lib.rs` (`RenderState`, `scale`, `restore_state`, `current_transform`,
`text_cache`, `draw_image_impl`) and `api.rs` (`ZoomedText`). Scaling is the same both ways, and `transform-rotation` is still ignored.

It is here as a part of Nova Desk and keeps Slint's licences, in `LICENSES`. With a new Slint, take the new renderer and
make the same changes, or drop this folder and the `[patch.crates-io]` lines in `Cargo.toml` if Slint can do it by then.

---


# Slint Software Renderer

This crate renders Slint GUIs on the CPU, without a GPU.
It runs on microcontrollers (MCUs) such as STM32, ESP32, and RP2040 in `no_std` environments,
and on any device with a framebuffer.
With Rust, it can render line by line, so the device doesn't need RAM for a full framebuffer.
The `slint` crate enables it by default with the `renderer-software` feature.

**NOTE**: This library is an **internal** crate of the [Slint project](https://slint.dev).
This crate should **not be used directly** by applications using Slint.
You should use the `slint` crate instead.

**WARNING**: This crate does not follow the semver convention for versioning and can
only be used with `version = "=x.y.z"` in Cargo.toml.
