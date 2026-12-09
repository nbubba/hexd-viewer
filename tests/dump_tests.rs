use std::io::{self, Cursor, Read};

use hexd::{dump, format_offset, render_line, validate, DumpOptions, DumpStats, LayoutError};

fn opts(width: usize) -> DumpOptions {
    DumpOptions { width, ..DumpOptions::default() }
}

#[test]
fn offsets_are_eight_lowercase_digits() {
    assert_eq!(format_offset(0), "00000000");
    assert_eq!(format_offset(0x1f), "0000001f");
    assert_eq!(format_offset(u64::from(u32::MAX)), "ffffffff");
}

#[test]
fn full_line_has_hex_and_gutter() {
    let line = render_line(0, b"nginx", &opts(8));
    assert!(line.starts_with("00000000  6e 67 69 6e 78 "));
    assert!(line.ends_with("|nginx   |"));
}

#[test]
fn non_printable_bytes_become_dots() {
    let line = render_line(0x10, &[0x00, 0x09, b'A', 0x7f], &opts(4));
    assert!(line.starts_with("00000010  "));
    assert!(line.ends_with("|..A.|"));
}

#[test]
fn groups_insert_extra_spaces() {
    let plain = render_line(0, &[0xde, 0xad, 0xbe, 0xef], &opts(4));
    assert!(plain.contains("de ad be ef "));
    let grouped = DumpOptions { width: 4, group: 2, start_offset: 0 };
    let line = render_line(0, &[0xde, 0xad, 0xbe, 0xef], &grouped);
    assert!(line.contains("de ad  be ef "));
}

#[test]
fn validate_rejects_bad_widths() {
    assert_eq!(validate(&opts(0)), Err(LayoutError::WidthOutOfRange(0)));
    assert_eq!(validate(&opts(65)), Err(LayoutError::WidthOutOfRange(65)));
    assert!(validate(&opts(16)).is_ok());
    let uneven = DumpOptions { width: 16, group: 3, start_offset: 0 };
    assert_eq!(
        validate(&uneven),
        Err(LayoutError::GroupMismatch { width: 16, group: 3 })
    );
}

#[test]
fn dump_streams_a_single_short_line() {
    let input = Cursor::new(b"nginx".to_vec());
    let mut out = Vec::new();
    let stats = dump(input, &mut out, &opts(16)).expect("dump succeeds");
    assert_eq!(stats.bytes, 5);
    assert_eq!(stats.lines, 1);
    let text = String::from_utf8(out).expect("ascii output");
    assert_eq!(text.lines().count(), 1);
    assert!(text.starts_with("00000000  6e 67 69 6e 78 "));
}

#[test]
fn dump_splits_long_input_into_lines() {
    let data: Vec<u8> = (0u8..40).collect();
    let mut out = Vec::new();
    let stats = dump(Cursor::new(data), &mut out, &opts(16)).expect("dump succeeds");
    assert_eq!(stats.bytes, 40);
    assert_eq!(stats.lines, 3);
    let text = String::from_utf8(out).expect("ascii output");
    let offsets: Vec<&str> = text.lines().map(|line| &line[..8]).collect();
    assert_eq!(offsets, ["00000000", "00000010", "00000020"]);
}

#[test]
fn empty_input_produces_no_lines() {
    let mut out = Vec::new();
    let stats = dump(Cursor::new(Vec::new()), &mut out, &opts(16)).expect("dump succeeds");
    assert_eq!(stats, DumpStats::default());
    assert!(out.is_empty());
}

#[test]
fn start_offset_shifts_the_first_line() {
    let options = DumpOptions { width: 16, group: 1, start_offset: 0x1000 };
    let mut out = Vec::new();
    dump(Cursor::new(b"ab".to_vec()), &mut out, &options).expect("dump succeeds");
    let text = String::from_utf8(out).expect("ascii output");
    assert!(text.starts_with("00001000  61 62 "));
}

struct FlakyReader {
    data: Vec<u8>,
    interrupted: bool,
}

impl Read for FlakyReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if !self.interrupted {
            self.interrupted = true;
            return Err(io::Error::new(io::ErrorKind::Interrupted, "wake up"));
        }
        let take = self.data.len().min(buf.len());
        buf[..take].copy_from_slice(&self.data[..take]);
        self.data.drain(..take);
        Ok(take)
    }
}

#[test]
fn interrupted_reads_are_retried() {
    let reader = FlakyReader { data: b"nginx".to_vec(), interrupted: false };
    let mut out = Vec::new();
    let stats = dump(reader, &mut out, &opts(16)).expect("dump succeeds");
    assert_eq!(stats.bytes, 5);
    let text = String::from_utf8(out).expect("ascii output");
    assert!(text.starts_with("00000000  6e 67 69 6e 78 "));
}

#[test]
fn partial_final_line_is_still_rendered() {
    let data: Vec<u8> = (0u8..20).collect();
    let mut out = Vec::new();
    let stats = dump(Cursor::new(data), &mut out, &opts(16)).expect("dump succeeds");
    assert_eq!(stats.bytes, 20);
    assert_eq!(stats.lines, 2);
    let text = String::from_utf8(out).expect("ascii output");
    let last = text.lines().last().expect("second line");
    assert!(last.starts_with("00000010  10 11 12 13 "));
}
