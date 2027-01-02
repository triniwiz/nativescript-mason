//! Zero-copy decoder & validator for `MASON_BATCH_PROTOCOL v1`.
//!
//! Wire format: little-endian, 4-byte aligned command buffer + separate UTF-8 string blob.
//! - Header (8B): `[u32 magic = 0x4D424154 ("MBAT")][u16 version = 1][u16 reserved = 0]`
//! - Every record starts with `[u8 opcode][u8 flags][u16 extra][u32 node_id]`, followed by a
//!   4-byte-padded payload.

use crate::style::arena::STYLE_BUFFER_SIZE;
use crate::style::StyleKeys;
use std::fmt;

/// Magic header for `MASON_BATCH_PROTOCOL` (`"MBAT"` = `0x4D424154`).
pub const MASON_BATCH_MAGIC: u32 = 0x4D42_4154;
/// Current protocol version.
pub const MASON_BATCH_VERSION: u16 = 1;
/// Size in bytes of the batch header.
pub const MASON_BATCH_HEADER_LEN: usize = 8;
/// Size in bytes of each record's common header.
pub const MASON_BATCH_RECORD_HEADER_LEN: usize = 8;

pub const OP_CREATE_NODE: u8 = 0x01;
pub const OP_DESTROY_NODE: u8 = 0x02;
pub const OP_INSERT_CHILD: u8 = 0x03;
pub const OP_REMOVE_CHILD: u8 = 0x04;
pub const OP_WRITE_STYLE_BYTES: u8 = 0x05;
pub const OP_COMMIT_STYLE: u8 = 0x06;
pub const OP_APPLY_CSS_DECLS: u8 = 0x07;
pub const OP_SET_TEXT: u8 = 0x08;
pub const OP_SET_IMAGE_SRC: u8 = 0x09;
pub const OP_SET_SCROLL_OPTIONS: u8 = 0x0A;
pub const OP_SET_INPUT_PROP: u8 = 0x0B;
pub const OP_SET_EVENT_MASK: u8 = 0x0C;
pub const OP_LAYOUT_ROOT: u8 = 0x0D;
pub const OP_SET_PSEUDO_STATE: u8 = 0x0E;
pub const OP_SET_ARIA: u8 = 0x0F;

/// `OP_CREATE_NODE` `kind` values.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchNodeKind {
    View = 0,
    Text = 1,
    TextNode = 2,
    Image = 3,
    Scroll = 4,
    Button = 5,
    Input = 6,
    TextArea = 7,
    List = 8,
    Li = 9,
    Br = 10,
    Foreign = 11,
}

impl BatchNodeKind {
    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::View),
            1 => Some(Self::Text),
            2 => Some(Self::TextNode),
            3 => Some(Self::Image),
            4 => Some(Self::Scroll),
            5 => Some(Self::Button),
            6 => Some(Self::Input),
            7 => Some(Self::TextArea),
            8 => Some(Self::List),
            9 => Some(Self::Li),
            10 => Some(Self::Br),
            11 => Some(Self::Foreign),
            _ => None,
        }
    }
}

/// `OP_CREATE_NODE` `nodeFlags` bits.
pub const NODE_FLAG_ANONYMOUS: u16 = 1 << 0;

/// `OP_SET_SCROLL_OPTIONS` `scroll_flags` bits.
pub const SCROLL_FLAG_X: u32 = 1 << 0;
pub const SCROLL_FLAG_Y: u32 = 1 << 1;
pub const SCROLL_FLAG_SHOW_INDICATOR: u32 = 1 << 2;
/// `OP_SET_SCROLL_OPTIONS` `extra` bit 0: apply `scrollTo(scroll_x, scroll_y)`.
pub const SCROLL_EXTRA_APPLY_SCROLL_TO: u16 = 1 << 0;

/// `OP_SET_INPUT_PROP` `prop_id` values.
pub const INPUT_PROP_VALUE: u16 = 1;
pub const INPUT_PROP_PLACEHOLDER: u16 = 2;
pub const INPUT_PROP_DISABLED: u16 = 3;
pub const INPUT_PROP_READONLY: u16 = 4;
pub const INPUT_PROP_SECURE: u16 = 5;
pub const INPUT_PROP_MULTILINE: u16 = 6;
pub const INPUT_PROP_MAX_LENGTH: u16 = 7;
pub const INPUT_PROP_CHECKED: u16 = 8;
pub const INPUT_PROP_FOCUS: u16 = 9;

/// `OP_SET_EVENT_MASK` bits.
pub const EVENT_MASK_TAP_CLICK: u32 = 1 << 0;
pub const EVENT_MASK_POINTER: u32 = 1 << 1;
pub const EVENT_MASK_HOVER: u32 = 1 << 2;
pub const EVENT_MASK_INPUT_CHANGE: u32 = 1 << 3;
pub const EVENT_MASK_FOCUS_BLUR: u32 = 1 << 4;
pub const EVENT_MASK_SCROLL: u32 = 1 << 5;
pub const EVENT_MASK_LAYOUT: u32 = 1 << 6;
pub const EVENT_MASK_KEY: u32 = 1 << 7;

/// `OP_SET_ARIA` `prop_id` values shared across all platforms (`MASON_BATCH_PROTOCOL v1`).
#[repr(u16)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MasonBatchAriaProp {
    Label = 1,
    Role = 2,
    Checked = 3,
    Disabled = 4,
    Expanded = 5,
    Hidden = 6,
    Selected = 7,
    Live = 8,
    ValueMin = 9,
    ValueMax = 10,
    ValueNow = 11,
    ValueText = 12,
}

impl MasonBatchAriaProp {
    #[inline]
    pub const fn from_u16(v: u16) -> Option<Self> {
        match v {
            1 => Some(Self::Label),
            2 => Some(Self::Role),
            3 => Some(Self::Checked),
            4 => Some(Self::Disabled),
            5 => Some(Self::Expanded),
            6 => Some(Self::Hidden),
            7 => Some(Self::Selected),
            8 => Some(Self::Live),
            9 => Some(Self::ValueMin),
            10 => Some(Self::ValueMax),
            11 => Some(Self::ValueNow),
            12 => Some(Self::ValueText),
            _ => None,
        }
    }

    #[inline]
    pub const fn as_attr_name(self) -> &'static str {
        match self {
            Self::Label => "aria-label",
            Self::Role => "role",
            Self::Checked => "aria-checked",
            Self::Disabled => "aria-disabled",
            Self::Expanded => "aria-expanded",
            Self::Hidden => "aria-hidden",
            Self::Selected => "aria-selected",
            Self::Live => "aria-live",
            Self::ValueMin => "aria-valuemin",
            Self::ValueMax => "aria-valuemax",
            Self::ValueNow => "aria-valuenow",
            Self::ValueText => "aria-valuetext",
        }
    }
}

/// Decode/validation error returned by [`BatchIter`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchError {
    /// Command buffer is shorter than the 8-byte header.
    TruncatedHeader,
    /// Magic value does not equal [`MASON_BATCH_MAGIC`].
    InvalidMagic(u32),
    /// Protocol version is not supported.
    UnsupportedVersion(u16),
    /// Command buffer ended mid-record at byte offset.
    TruncatedRecord { offset: usize },
    /// Unknown opcode byte at byte offset.
    UnknownOpcode { opcode: u8, offset: usize },
    /// `OP_WRITE_STYLE_BYTES` writes past `STYLE_BUFFER_SIZE`.
    StyleOutOfBounds {
        style_offset: u16,
        byte_len: u16,
        offset: usize,
    },
    /// String `(str_offset, str_len)` extends past the string blob.
    StringOutOfBounds {
        str_offset: u32,
        str_len: u32,
        offset: usize,
    },
    /// String slice in the string blob is not valid UTF-8.
    InvalidUtf8 {
        str_offset: u32,
        str_len: u32,
        offset: usize,
    },
}

impl fmt::Display for BatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::TruncatedHeader => write!(f, "batch buffer shorter than 8-byte header"),
            Self::InvalidMagic(m) => write!(f, "invalid batch magic 0x{m:08X}"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported batch version {v}"),
            Self::TruncatedRecord { offset } => {
                write!(f, "truncated batch record at byte offset {offset}")
            }
            Self::UnknownOpcode { opcode, offset } => {
                write!(f, "unknown batch opcode 0x{opcode:02X} at byte offset {offset}")
            }
            Self::StyleOutOfBounds {
                style_offset,
                byte_len,
                offset,
            } => write!(
                f,
                "style write [{style_offset}..+{byte_len}] exceeds {STYLE_BUFFER_SIZE}B at offset {offset}"
            ),
            Self::StringOutOfBounds {
                str_offset,
                str_len,
                offset,
            } => write!(
                f,
                "string slice [{str_offset}..+{str_len}] out of bounds at offset {offset}"
            ),
            Self::InvalidUtf8 {
                str_offset,
                str_len,
                offset,
            } => write!(
                f,
                "invalid UTF-8 string slice [{str_offset}..+{str_len}] at offset {offset}"
            ),
        }
    }
}

impl std::error::Error for BatchError {}

/// A decoded zero-copy command from a `MASON_BATCH_PROTOCOL v1` buffer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BatchCmd<'a> {
    CreateNode {
        node_id: u32,
        flags: u8,
        extra: u16,
        kind: u8,
        subkind: u8,
        node_flags: u16,
    },
    DestroyNode {
        node_id: u32,
    },
    InsertChild {
        node_id: u32,
        child_id: u32,
        index: i32,
    },
    RemoveChild {
        node_id: u32,
        child_id: u32,
    },
    WriteStyleBytes {
        node_id: u32,
        style_offset: u16,
        bytes: &'a [u8],
    },
    CommitStyle {
        node_id: u32,
        state_low_lo: u32,
        state_low_hi: u32,
        state_high_lo: u32,
        state_high_hi: u32,
    },
    ApplyCssDecls {
        node_id: u32,
        decls: &'a str,
    },
    SetText {
        node_id: u32,
        text: &'a str,
    },
    SetImageSrc {
        node_id: u32,
        src: &'a str,
    },
    SetScrollOptions {
        node_id: u32,
        apply_scroll_to: bool,
        scroll_flags: u32,
        scroll_x: f32,
        scroll_y: f32,
    },
    SetInputProp {
        node_id: u32,
        prop_id: u16,
        int_val: u16,
        str_val: &'a str,
    },
    SetEventMask {
        node_id: u32,
        event_mask: u32,
    },
    LayoutRoot {
        node_id: u32,
        avail_width: f32,
        avail_height: f32,
        dpi_scale: f32,
    },
    SetPseudoState {
        node_id: u32,
        pseudo_mask: u16,
    },
    SetAria {
        node_id: u32,
        prop_id: u16,
        value: &'a str,
    },
}

/// Combines the four `u32` words of `OP_COMMIT_STYLE` into a 128-bit `StateKeys` mask.
#[inline]
pub const fn commit_state_u128(low_lo: u32, low_hi: u32, high_lo: u32, high_hi: u32) -> u128 {
    (low_lo as u128)
        | ((low_hi as u128) << 32)
        | ((high_lo as u128) << 64)
        | ((high_hi as u128) << 96)
}

/// Combines the four `u32` words of `OP_COMMIT_STYLE` into `(low, high)` `u64` halves.
#[inline]
pub const fn commit_state_halves(low_lo: u32, low_hi: u32, high_lo: u32, high_hi: u32) -> (u64, u64) {
    (
        (low_lo as u64) | ((low_hi as u64) << 32),
        (high_lo as u64) | ((high_hi as u64) << 32),
    )
}

#[inline]
fn align4(n: usize) -> usize {
    (n + 3) & !3
}

#[inline]
fn read_u16(buf: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([buf[at], buf[at + 1]])
}

#[inline]
fn read_u32(buf: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([buf[at], buf[at + 1], buf[at + 2], buf[at + 3]])
}

#[inline]
fn read_i32(buf: &[u8], at: usize) -> i32 {
    i32::from_le_bytes([buf[at], buf[at + 1], buf[at + 2], buf[at + 3]])
}

#[inline]
fn read_f32(buf: &[u8], at: usize) -> f32 {
    f32::from_le_bytes([buf[at], buf[at + 1], buf[at + 2], buf[at + 3]])
}

/// Zero-copy streaming iterator over a `MASON_BATCH_PROTOCOL v1` command buffer.
#[derive(Debug, Clone)]
pub struct BatchIter<'a> {
    cmds: &'a [u8],
    strings: &'a [u8],
    pos: usize,
    failed: bool,
}

impl<'a> BatchIter<'a> {
    /// Validates the 8-byte header and returns an iterator over the records.
    pub fn new(cmds: &'a [u8], strings: &'a [u8]) -> Result<Self, BatchError> {
        if cmds.len() < MASON_BATCH_HEADER_LEN {
            return Err(BatchError::TruncatedHeader);
        }
        let magic = read_u32(cmds, 0);
        if magic != MASON_BATCH_MAGIC {
            return Err(BatchError::InvalidMagic(magic));
        }
        let version = read_u16(cmds, 4);
        if version != MASON_BATCH_VERSION {
            return Err(BatchError::UnsupportedVersion(version));
        }
        Ok(Self {
            cmds,
            strings,
            pos: MASON_BATCH_HEADER_LEN,
            failed: false,
        })
    }

    /// Current byte offset within the command buffer.
    #[inline]
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Remaining undecoded bytes in the command buffer.
    #[inline]
    pub fn remaining(&self) -> usize {
        self.cmds.len().saturating_sub(self.pos)
    }

    #[inline]
    fn resolve_str(&self, str_offset: u32, str_len: u32, record_offset: usize) -> Result<&'a str, BatchError> {
        if str_len == 0 {
            if (str_offset as usize) <= self.strings.len() {
                return Ok("");
            }
            return Err(BatchError::StringOutOfBounds {
                str_offset,
                str_len,
                offset: record_offset,
            });
        }
        let start = str_offset as usize;
        let len = str_len as usize;
        let end = start.checked_add(len).ok_or(BatchError::StringOutOfBounds {
            str_offset,
            str_len,
            offset: record_offset,
        })?;
        let slice = self
            .strings
            .get(start..end)
            .ok_or(BatchError::StringOutOfBounds {
                str_offset,
                str_len,
                offset: record_offset,
            })?;
        std::str::from_utf8(slice).map_err(|_| BatchError::InvalidUtf8 {
            str_offset,
            str_len,
            offset: record_offset,
        })
    }

    #[inline]
    fn resolve_str_at(&self, base: usize, off_pos: usize) -> Result<&'a str, BatchError> {
        let str_offset = read_u32(self.cmds, base + off_pos);
        let str_len = read_u32(self.cmds, base + off_pos + 4);
        self.resolve_str(str_offset, str_len, base)
    }

    fn decode_next(&mut self) -> Result<BatchCmd<'a>, BatchError> {
        let base = self.pos;
        if base + MASON_BATCH_RECORD_HEADER_LEN > self.cmds.len() {
            return Err(BatchError::TruncatedRecord { offset: base });
        }
        let opcode = self.cmds[base];
        let flags = self.cmds[base + 1];
        let extra = read_u16(self.cmds, base + 2);
        let node_id = read_u32(self.cmds, base + 4);

        let require = |total: usize| -> Result<(), BatchError> {
            match base.checked_add(total) {
                Some(end) if end <= self.cmds.len() => Ok(()),
                _ => Err(BatchError::TruncatedRecord { offset: base }),
            }
        };

        let (cmd, record_len) = match opcode {
            OP_CREATE_NODE => {
                require(12)?;
                (
                    BatchCmd::CreateNode {
                        node_id,
                        flags,
                        extra,
                        kind: self.cmds[base + 8],
                        subkind: self.cmds[base + 9],
                        node_flags: read_u16(self.cmds, base + 10),
                    },
                    12,
                )
            }
            OP_DESTROY_NODE => (BatchCmd::DestroyNode { node_id }, 8),
            OP_INSERT_CHILD => {
                require(16)?;
                (
                    BatchCmd::InsertChild {
                        node_id,
                        child_id: read_u32(self.cmds, base + 8),
                        index: read_i32(self.cmds, base + 12),
                    },
                    16,
                )
            }
            OP_REMOVE_CHILD => {
                require(12)?;
                (
                    BatchCmd::RemoveChild {
                        node_id,
                        child_id: read_u32(self.cmds, base + 8),
                    },
                    12,
                )
            }
            OP_WRITE_STYLE_BYTES => {
                require(12)?;
                let style_offset = read_u16(self.cmds, base + 8);
                let byte_len = read_u16(self.cmds, base + 10);
                let padded = align4(byte_len as usize);
                require(12 + padded)?;
                let start = style_offset as usize;
                let end = start + byte_len as usize;
                let rc_start = StyleKeys::REF_COUNT as usize;
                let rc_end = rc_start + 4;
                if end > STYLE_BUFFER_SIZE || (byte_len > 0 && start < rc_end && end > rc_start) {
                    return Err(BatchError::StyleOutOfBounds {
                        style_offset,
                        byte_len,
                        offset: base,
                    });
                }
                let bytes = &self.cmds[base + 12..base + 12 + byte_len as usize];
                (
                    BatchCmd::WriteStyleBytes {
                        node_id,
                        style_offset,
                        bytes,
                    },
                    12 + padded,
                )
            }
            OP_COMMIT_STYLE => {
                require(24)?;
                (
                    BatchCmd::CommitStyle {
                        node_id,
                        state_low_lo: read_u32(self.cmds, base + 8),
                        state_low_hi: read_u32(self.cmds, base + 12),
                        state_high_lo: read_u32(self.cmds, base + 16),
                        state_high_hi: read_u32(self.cmds, base + 20),
                    },
                    24,
                )
            }
            OP_APPLY_CSS_DECLS => {
                require(16)?;
                (BatchCmd::ApplyCssDecls { node_id, decls: self.resolve_str_at(base, 8)? }, 16)
            }
            OP_SET_TEXT => {
                require(16)?;
                (BatchCmd::SetText { node_id, text: self.resolve_str_at(base, 8)? }, 16)
            }
            OP_SET_IMAGE_SRC => {
                require(16)?;
                (BatchCmd::SetImageSrc { node_id, src: self.resolve_str_at(base, 8)? }, 16)
            }
            OP_SET_SCROLL_OPTIONS => {
                require(20)?;
                (
                    BatchCmd::SetScrollOptions {
                        node_id,
                        apply_scroll_to: (extra & SCROLL_EXTRA_APPLY_SCROLL_TO) != 0,
                        scroll_flags: read_u32(self.cmds, base + 8),
                        scroll_x: read_f32(self.cmds, base + 12),
                        scroll_y: read_f32(self.cmds, base + 16),
                    },
                    20,
                )
            }
            OP_SET_INPUT_PROP => {
                require(20)?;
                (
                    BatchCmd::SetInputProp {
                        node_id,
                        prop_id: read_u16(self.cmds, base + 8),
                        int_val: read_u16(self.cmds, base + 10),
                        str_val: self.resolve_str_at(base, 12)?,
                    },
                    20,
                )
            }
            OP_SET_EVENT_MASK => {
                require(12)?;
                (BatchCmd::SetEventMask { node_id, event_mask: read_u32(self.cmds, base + 8) }, 12)
            }
            OP_LAYOUT_ROOT => {
                require(20)?;
                (
                    BatchCmd::LayoutRoot {
                        node_id,
                        avail_width: read_f32(self.cmds, base + 8),
                        avail_height: read_f32(self.cmds, base + 12),
                        dpi_scale: read_f32(self.cmds, base + 16),
                    },
                    20,
                )
            }
            OP_SET_PSEUDO_STATE => {
                require(12)?;
                (BatchCmd::SetPseudoState { node_id, pseudo_mask: read_u16(self.cmds, base + 8) }, 12)
            }
            OP_SET_ARIA => {
                require(20)?;
                (
                    BatchCmd::SetAria {
                        node_id,
                        prop_id: read_u16(self.cmds, base + 8),
                        value: self.resolve_str_at(base, 12)?,
                    },
                    20,
                )
            }
            _ => return Err(BatchError::UnknownOpcode { opcode, offset: base }),
        };
        self.pos = base + record_len;
        Ok(cmd)
    }
}

impl<'a> Iterator for BatchIter<'a> {
    type Item = Result<BatchCmd<'a>, BatchError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.failed || self.pos >= self.cmds.len() {
            return None;
        }
        match self.decode_next() {
            Ok(cmd) => Some(Ok(cmd)),
            Err(e) => {
                self.failed = true;
                Some(Err(e))
            }
        }
    }
}

/// Validates an entire batch buffer and returns the number of decoded commands.
pub fn validate_batch(cmds: &[u8], strings: &[u8]) -> Result<usize, BatchError> {
    let mut count = 0usize;
    for item in BatchIter::new(cmds, strings)? {
        item?;
        count += 1;
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Builder {
        cmds: Vec<u8>,
        strings: Vec<u8>,
    }

    impl Builder {
        fn new() -> Self {
            let mut cmds = Vec::new();
            cmds.extend_from_slice(&MASON_BATCH_MAGIC.to_le_bytes());
            cmds.extend_from_slice(&MASON_BATCH_VERSION.to_le_bytes());
            cmds.extend_from_slice(&0u16.to_le_bytes());
            Self {
                cmds,
                strings: Vec::new(),
            }
        }

        fn push_u16(&mut self, v: u16) {
            self.cmds.extend_from_slice(&v.to_le_bytes());
        }

        fn push_u32(&mut self, v: u32) {
            self.cmds.extend_from_slice(&v.to_le_bytes());
        }

        fn push_f32(&mut self, v: f32) {
            self.cmds.extend_from_slice(&v.to_le_bytes());
        }

        fn push_header(&mut self, opcode: u8, flags: u8, extra: u16, node_id: u32) {
            self.cmds.push(opcode);
            self.cmds.push(flags);
            self.push_u16(extra);
            self.push_u32(node_id);
        }

        fn push_str_ref(&mut self, s: &str) {
            let off = self.strings.len() as u32;
            self.strings.extend_from_slice(s.as_bytes());
            self.push_u32(off);
            self.push_u32(s.len() as u32);
        }
    }

    #[test]
    fn decodes_all_fifteen_opcodes() {
        let mut b = Builder::new();

        // 0x01..0x04 tree ops
        b.push_header(OP_CREATE_NODE, 0, 0, 1);
        b.cmds.extend_from_slice(&[BatchNodeKind::Text as u8, 2]);
        b.push_u16(NODE_FLAG_ANONYMOUS);
        b.push_header(OP_DESTROY_NODE, 0, 0, 99);
        b.push_header(OP_INSERT_CHILD, 0, 0, 1);
        b.push_u32(2);
        b.cmds.extend_from_slice(&(-1i32).to_le_bytes());
        b.push_header(OP_REMOVE_CHILD, 0, 0, 1);
        b.push_u32(2);

        // 0x05 OP_WRITE_STYLE_BYTES (5 bytes -> padded to 8)
        b.push_header(OP_WRITE_STYLE_BYTES, 0, 0, 1);
        b.push_u16(324);
        b.push_u16(5);
        b.cmds.extend_from_slice(&[0x11, 0x22, 0x33, 0x44, 0x01, 0, 0, 0]);

        // 0x06 OP_COMMIT_STYLE
        b.push_header(OP_COMMIT_STYLE, 0, 0, 1);
        for w in [1u32, 2, 3, 4] {
            b.push_u32(w);
        }

        // 0x07..0x09 string ops
        b.push_header(OP_APPLY_CSS_DECLS, 0, 0, 1);
        b.push_str_ref("display:flex;gap:8px");
        b.push_header(OP_SET_TEXT, 0, 0, 2);
        b.push_str_ref("hello 🚀");
        b.push_header(OP_SET_IMAGE_SRC, 0, 0, 3);
        b.push_str_ref("https://example.com/a.png");

        // 0x0A OP_SET_SCROLL_OPTIONS
        b.push_header(OP_SET_SCROLL_OPTIONS, 0, SCROLL_EXTRA_APPLY_SCROLL_TO, 4);
        b.push_u32(SCROLL_FLAG_Y | SCROLL_FLAG_SHOW_INDICATOR);
        b.push_f32(12.5);
        b.push_f32(240.0);

        // 0x0B OP_SET_INPUT_PROP
        b.push_header(OP_SET_INPUT_PROP, 0, 0, 5);
        b.push_u16(INPUT_PROP_PLACEHOLDER);
        b.push_u16(0);
        b.push_str_ref("Enter name");

        // 0x0C..0x0F events, layout, pseudo, aria
        b.push_header(OP_SET_EVENT_MASK, 0, 0, 1);
        b.push_u32(EVENT_MASK_TAP_CLICK | EVENT_MASK_SCROLL);
        b.push_header(OP_LAYOUT_ROOT, 0, 0, 1);
        b.push_f32(390.0);
        b.push_f32(-1.0);
        b.push_f32(3.0);
        b.push_header(OP_SET_PSEUDO_STATE, 0, 0, 1);
        b.push_u16(0x0005);
        b.push_u16(0);
        b.push_header(OP_SET_ARIA, 0, 0, 6);
        b.push_u16(1);
        b.push_u16(0);
        b.push_str_ref("Submit");

        let decoded: Vec<BatchCmd<'_>> = BatchIter::new(&b.cmds, &b.strings)
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(decoded.len(), 15);
        assert_eq!(validate_batch(&b.cmds, &b.strings), Ok(15));
        assert_eq!(decoded[0], BatchCmd::CreateNode { node_id: 1, flags: 0, extra: 0, kind: BatchNodeKind::Text as u8, subkind: 2, node_flags: NODE_FLAG_ANONYMOUS });
        assert_eq!(decoded[1], BatchCmd::DestroyNode { node_id: 99 });
        assert_eq!(decoded[2], BatchCmd::InsertChild { node_id: 1, child_id: 2, index: -1 });
        assert_eq!(decoded[3], BatchCmd::RemoveChild { node_id: 1, child_id: 2 });
        assert_eq!(decoded[4], BatchCmd::WriteStyleBytes { node_id: 1, style_offset: 324, bytes: &[0x11, 0x22, 0x33, 0x44, 0x01] });
        assert_eq!(decoded[5], BatchCmd::CommitStyle { node_id: 1, state_low_lo: 1, state_low_hi: 2, state_high_lo: 3, state_high_hi: 4 });
        assert_eq!(commit_state_halves(1, 2, 3, 4), (1u64 | (2u64 << 32), 3u64 | (4u64 << 32)));
        assert_eq!(commit_state_u128(1, 2, 3, 4), 1u128 | (2u128 << 32) | (3u128 << 64) | (4u128 << 96));
        assert_eq!(decoded[6], BatchCmd::ApplyCssDecls { node_id: 1, decls: "display:flex;gap:8px" });
        assert_eq!(decoded[7], BatchCmd::SetText { node_id: 2, text: "hello 🚀" });
        assert_eq!(decoded[8], BatchCmd::SetImageSrc { node_id: 3, src: "https://example.com/a.png" });
        assert_eq!(decoded[9], BatchCmd::SetScrollOptions { node_id: 4, apply_scroll_to: true, scroll_flags: SCROLL_FLAG_Y | SCROLL_FLAG_SHOW_INDICATOR, scroll_x: 12.5, scroll_y: 240.0 });
        assert_eq!(decoded[10], BatchCmd::SetInputProp { node_id: 5, prop_id: INPUT_PROP_PLACEHOLDER, int_val: 0, str_val: "Enter name" });
        assert_eq!(decoded[11], BatchCmd::SetEventMask { node_id: 1, event_mask: EVENT_MASK_TAP_CLICK | EVENT_MASK_SCROLL });
        assert_eq!(decoded[12], BatchCmd::LayoutRoot { node_id: 1, avail_width: 390.0, avail_height: -1.0, dpi_scale: 3.0 });
        assert_eq!(decoded[13], BatchCmd::SetPseudoState { node_id: 1, pseudo_mask: 0x0005 });
        assert_eq!(decoded[14], BatchCmd::SetAria { node_id: 6, prop_id: MasonBatchAriaProp::Label as u16, value: "Submit" });
    }

    #[test]
    fn pins_shared_aria_prop_ids() {
        let expected: [(u16, MasonBatchAriaProp, &str); 12] = [
            (1, MasonBatchAriaProp::Label, "aria-label"),
            (2, MasonBatchAriaProp::Role, "role"),
            (3, MasonBatchAriaProp::Checked, "aria-checked"),
            (4, MasonBatchAriaProp::Disabled, "aria-disabled"),
            (5, MasonBatchAriaProp::Expanded, "aria-expanded"),
            (6, MasonBatchAriaProp::Hidden, "aria-hidden"),
            (7, MasonBatchAriaProp::Selected, "aria-selected"),
            (8, MasonBatchAriaProp::Live, "aria-live"),
            (9, MasonBatchAriaProp::ValueMin, "aria-valuemin"),
            (10, MasonBatchAriaProp::ValueMax, "aria-valuemax"),
            (11, MasonBatchAriaProp::ValueNow, "aria-valuenow"),
            (12, MasonBatchAriaProp::ValueText, "aria-valuetext"),
        ];
        for (id, prop, attr) in expected {
            assert_eq!(prop as u16, id);
            assert_eq!(MasonBatchAriaProp::from_u16(id), Some(prop));
            assert_eq!(prop.as_attr_name(), attr);
        }
        assert_eq!(MasonBatchAriaProp::from_u16(0), None);
        assert_eq!(MasonBatchAriaProp::from_u16(13), None);
    }

    #[test]
    fn rejects_invalid_headers_and_bounds() {
        assert_eq!(BatchIter::new(&[0; 4], &[]).unwrap_err(), BatchError::TruncatedHeader);

        let mut bad_magic = [0u8; 8];
        bad_magic[0..4].copy_from_slice(&0x1234_5678u32.to_le_bytes());
        assert_eq!(BatchIter::new(&bad_magic, &[]).unwrap_err(), BatchError::InvalidMagic(0x1234_5678));

        let mut bad_ver = [0u8; 8];
        bad_ver[0..4].copy_from_slice(&MASON_BATCH_MAGIC.to_le_bytes());
        bad_ver[4..6].copy_from_slice(&2u16.to_le_bytes());
        assert_eq!(BatchIter::new(&bad_ver, &[]).unwrap_err(), BatchError::UnsupportedVersion(2));

        // Style out of bounds
        let mut b = Builder::new();
        b.push_header(OP_WRITE_STYLE_BYTES, 0, 0, 1);
        b.cmds.extend_from_slice(&(STYLE_BUFFER_SIZE as u16 - 2).to_le_bytes());
        b.cmds.extend_from_slice(&4u16.to_le_bytes());
        b.cmds.extend_from_slice(&[0u8; 4]);
        let err = validate_batch(&b.cmds, &b.strings).unwrap_err();
        assert!(matches!(err, BatchError::StyleOutOfBounds { .. }));

        // String out of bounds
        let mut b = Builder::new();
        b.push_header(OP_SET_TEXT, 0, 0, 1);
        b.cmds.extend_from_slice(&0u32.to_le_bytes());
        b.cmds.extend_from_slice(&10u32.to_le_bytes());
        let err = validate_batch(&b.cmds, b"hi").unwrap_err();
        assert!(matches!(err, BatchError::StringOutOfBounds { .. }));

        // Invalid UTF-8
        let mut b = Builder::new();
        b.push_header(OP_SET_TEXT, 0, 0, 1);
        b.cmds.extend_from_slice(&0u32.to_le_bytes());
        b.cmds.extend_from_slice(&2u32.to_le_bytes());
        let err = validate_batch(&b.cmds, &[0xFF, 0xFE]).unwrap_err();
        assert!(matches!(err, BatchError::InvalidUtf8 { .. }));

        // Unknown opcode
        let mut b = Builder::new();
        b.push_header(0x7F, 0, 0, 1);
        let err = validate_batch(&b.cmds, &[]).unwrap_err();
        assert_eq!(err, BatchError::UnknownOpcode { opcode: 0x7F, offset: 8 });
    }

    #[test]
    fn rejects_style_writes_overlapping_ref_count() {
        let rc = StyleKeys::REF_COUNT as u16;
        for (off, len) in [(rc, 4u16), (rc - 2, 4), (rc + 2, 4), (rc - 4, 12), (rc + 3, 1)] {
            let mut b = Builder::new();
            b.push_header(OP_WRITE_STYLE_BYTES, 0, 0, 1);
            b.cmds.extend_from_slice(&off.to_le_bytes());
            b.cmds.extend_from_slice(&len.to_le_bytes());
            b.cmds.extend(std::iter::repeat_n(0u8, align4(len as usize)));
            let err = validate_batch(&b.cmds, &[]).unwrap_err();
            assert_eq!(
                err,
                BatchError::StyleOutOfBounds { style_offset: off, byte_len: len, offset: 8 },
                "expected REF_COUNT overlap rejection for {off}..+{len}"
            );
        }
        // Adjacent non-overlapping writes before and after REF_COUNT must succeed.
        for (off, len) in [(rc - 4, 4u16), (rc + 4, 4)] {
            let mut b = Builder::new();
            b.push_header(OP_WRITE_STYLE_BYTES, 0, 0, 1);
            b.cmds.extend_from_slice(&off.to_le_bytes());
            b.cmds.extend_from_slice(&len.to_le_bytes());
            b.cmds.extend_from_slice(&[0u8; 4]);
            assert_eq!(validate_batch(&b.cmds, &[]), Ok(1));
        }
    }
}
