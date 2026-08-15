# hexd-viewer

A hex dump viewer built on the Rust standard library. Input is streamed
through a `BufReader` and printed one line at a time, with an eight-digit
offset column, a hex column sized by `--width`, and an ASCII gutter on the
right. Bytes that are not printable ASCII show up as dots in the gutter.

    cargo run --quiet -- file.bin --width 16

Options: `--width N` (1-64, default 16), `--group N` (default 1), `--start N`
(decimal or `0x` hex). Exit codes: 0 on success, 1 on an I/O failure, 2 on a
bad argument or layout.

Source: https://github.com/nbubba/hexd-viewer
