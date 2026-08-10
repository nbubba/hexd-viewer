//! Line-oriented hex dump rendering.
//!
//! A dump line carries three columns: the offset, the hex bytes and an ASCII
//! gutter. [`dump`] wraps the reader in a [`BufReader`] and writes one line per
//! chunk, so inputs larger than memory are fine. [`render_line`] is exposed
//! separately for callers that already hold the bytes.

use std::fmt;
use std::io::{self, BufReader, Read, Write};

/// Largest number of bytes accepted per line.
pub const MAX_WIDTH: usize = 64;

/// Smallest number of bytes accepted per line.
pub const MIN_WIDTH: usize = 1;

/// Column layout and the value of the first printed offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DumpOptions {
    /// Bytes rendered per line.
    pub width: usize,
    /// Bytes per space-separated group inside the hex column.
    pub group: usize,
    /// Offset assigned to the first byte of the input.
    pub start_offset: u64,
}

impl Default for DumpOptions {
    fn default() -> Self {
        DumpOptions { width: 16, group: 1, start_offset: 0 }
    }
}

impl DumpOptions {
    /// Build options with the default group size and start offset.
    pub fn with_width(width: usize) -> Self {
        DumpOptions { width, ..DumpOptions::default() }
    }
}

/// Layout problems detected before any input is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutError {
    /// Width fell outside [`MIN_WIDTH`]..=[`MAX_WIDTH`].
    WidthOutOfRange(usize),
    /// Group size was zero, or it does not divide the width.
    GroupMismatch { width: usize, group: usize },
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LayoutError::WidthOutOfRange(width) => write!(
                f,
                "width {width} is outside the supported range {MIN_WIDTH}..={MAX_WIDTH}"
            ),
            LayoutError::GroupMismatch { width, group } => {
                write!(f, "group {group} does not divide width {width}")
            }
        }
    }
}

impl std::error::Error for LayoutError {}

/// Totals reported after a successful run.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DumpStats {
    /// Bytes written in total.
    pub bytes: u64,
    /// Number of rendered lines.
    pub lines: u64,
}

/// Check that a layout can be rendered.
pub fn validate(opts: &DumpOptions) -> Result<(), LayoutError> {
    if !(MIN_WIDTH..=MAX_WIDTH).contains(&opts.width) {
        return Err(LayoutError::WidthOutOfRange(opts.width));
    }
    if opts.group == 0 || opts.width % opts.group != 0 {
        return Err(LayoutError::GroupMismatch { width: opts.width, group: opts.group });
    }
    Ok(())
}

/// Format an offset as lowercase hexadecimal, padded to eight digits.
pub fn format_offset(offset: u64) -> String {
    format!("{offset:08x}")
}

/// Render one line: offset, hex column, ASCII gutter.
pub fn render_line(offset: u64, bytes: &[u8], opts: &DumpOptions) -> String {
    let width = opts.width.max(MIN_WIDTH);
    let mut line = String::with_capacity(width * 4 + 16);
    line.push_str(&format_offset(offset));
    line.push_str("  ");
    for column in 0..width {
        if column > 0 && opts.group > 1 && column % opts.group == 0 {
            line.push(' ');
        }
        match bytes.get(column) {
            Some(byte) => {
                line.push_str(&format!("{byte:02x}"));
                line.push(' ');
            }
            None => line.push_str("   "),
        }
    }
    line.push('|');
    for column in 0..width {
        match bytes.get(column) {
            Some(byte) if byte.is_ascii_graphic() || *byte == b' ' => line.push(*byte as char),
            Some(_) => line.push('.'),
            None => line.push(' '),
        }
    }
    line.push('|');
    line
}

/// Read exactly one chunk, retrying interrupted reads.
fn fill<R: Read>(reader: &mut R, chunk: &mut [u8]) -> io::Result<usize> {
    let mut filled = 0;
    while filled < chunk.len() {
        match reader.read(&mut chunk[filled..]) {
            Ok(0) => break,
            Ok(count) => filled += count,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
    Ok(filled)
}

/// Stream `reader` through a buffered reader, writing one line per chunk.
pub fn dump<R: Read, W: Write>(
    reader: R,
    writer: &mut W,
    opts: &DumpOptions,
) -> io::Result<DumpStats> {
    let width = opts.width.max(MIN_WIDTH);
    let mut reader = BufReader::with_capacity(width * 32, reader);
    let mut chunk = vec![0u8; width];
    let mut offset = opts.start_offset;
    let mut stats = DumpStats::default();
    loop {
        let filled = fill(&mut reader, &mut chunk)?;
        if filled == 0 {
            break;
        }
        let line = render_line(offset, &chunk[..filled], opts);
        writeln!(writer, "{line}")?;
        offset = offset.wrapping_add(filled as u64);
        stats.bytes += filled as u64;
        stats.lines += 1;
        if filled < chunk.len() {
            break;
        }
    }
    Ok(stats)
}
