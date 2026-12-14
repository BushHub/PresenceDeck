//! Frames of the Discord IPC protocol: a little-endian `u32` opcode, a
//! little-endian `u32` body length and a JSON body.

use std::fmt;

/// Largest body the core accepts. Discord's own messages are a few kilobytes,
/// so anything bigger means the stream is out of step.
const MAX_BODY: usize = 1024 * 1024;

const HEADER: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opcode {
    Handshake = 0,
    Frame = 1,
    Close = 2,
    Ping = 3,
    Pong = 4,
}

impl Opcode {
    fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Handshake),
            1 => Some(Self::Frame),
            2 => Some(Self::Close),
            3 => Some(Self::Ping),
            4 => Some(Self::Pong),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Frame {
    pub op: Opcode,
    pub body: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FrameError {
    UnknownOpcode(u32),
    TooLarge(usize),
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownOpcode(op) => write!(f, "unknown opcode {op}"),
            Self::TooLarge(len) => write!(f, "frame of {len} bytes is too large"),
        }
    }
}

/// Encodes one frame.
pub fn encode(op: Opcode, body: &[u8]) -> Result<Vec<u8>, FrameError> {
    if body.len() > MAX_BODY {
        return Err(FrameError::TooLarge(body.len()));
    }
    let len = u32::try_from(body.len()).map_err(|_| FrameError::TooLarge(body.len()))?;
    let mut out = Vec::with_capacity(HEADER + body.len());
    out.extend_from_slice(&(op as u32).to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(body);
    Ok(out)
}

/// Collects bytes as they arrive and splits them into frames.
#[derive(Default)]
pub struct Decoder {
    buf: Vec<u8>,
}

impl Decoder {
    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// Returns the next complete frame, or `None` until more bytes arrive.
    pub fn next_frame(&mut self) -> Result<Option<Frame>, FrameError> {
        let Some((op, len)) = self.header() else {
            return Ok(None);
        };
        let op = Opcode::from_u32(op).ok_or(FrameError::UnknownOpcode(op))?;
        if len > MAX_BODY {
            return Err(FrameError::TooLarge(len));
        }
        if self.buf.len() < HEADER + len {
            return Ok(None);
        }
        let body = self.buf[HEADER..HEADER + len].to_vec();
        self.buf.drain(..HEADER + len);
        Ok(Some(Frame { op, body }))
    }

    fn header(&self) -> Option<(u32, usize)> {
        let op = u32::from_le_bytes(self.buf.get(0..4)?.try_into().ok()?);
        let len = u32::from_le_bytes(self.buf.get(4..8)?.try_into().ok()?);
        Some((op, usize::try_from(len).ok()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_writes_little_endian_header() {
        assert_eq!(
            encode(Opcode::Frame, b"{}"),
            Ok(vec![1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}'])
        );
    }

    #[test]
    fn decoder_waits_for_whole_frames() {
        let mut decoder = Decoder::default();
        let bytes = encode(Opcode::Ping, b"{\"a\":1}").unwrap_or_default();
        decoder.push(&bytes[..3]);
        assert_eq!(decoder.next_frame(), Ok(None));
        decoder.push(&bytes[3..9]);
        assert_eq!(decoder.next_frame(), Ok(None));
        decoder.push(&bytes[9..]);
        assert_eq!(
            decoder.next_frame(),
            Ok(Some(Frame {
                op: Opcode::Ping,
                body: b"{\"a\":1}".to_vec()
            }))
        );
        assert_eq!(decoder.next_frame(), Ok(None));
    }

    #[test]
    fn decoder_splits_several_frames() {
        let mut decoder = Decoder::default();
        let mut bytes = encode(Opcode::Frame, b"1").unwrap_or_default();
        bytes.extend(encode(Opcode::Close, b"22").unwrap_or_default());
        decoder.push(&bytes);
        assert_eq!(
            decoder.next_frame().ok().flatten().map(|f| f.op),
            Some(Opcode::Frame)
        );
        assert_eq!(
            decoder.next_frame().ok().flatten().map(|f| f.body),
            Some(b"22".to_vec())
        );
    }

    #[test]
    fn decoder_rejects_garbage() {
        let mut decoder = Decoder::default();
        decoder.push(&[9, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(decoder.next_frame(), Err(FrameError::UnknownOpcode(9)));

        let mut decoder = Decoder::default();
        decoder.push(&[1, 0, 0, 0, 0xff, 0xff, 0xff, 0x7f]);
        assert!(matches!(decoder.next_frame(), Err(FrameError::TooLarge(_))));
    }
}
