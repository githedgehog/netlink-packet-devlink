// SPDX-License-Identifier: MIT

//! `struct nla_bitfield32`, the eight-byte attribute devlink uses for reload
//! actions and limits.

use netlink_packet_core::{parse_u32, DecodeError};

/// A `struct nla_bitfield32`: a set of bits plus a mask saying which of them
/// the sender is actually talking about.
///
/// This is **not** a `u32` attribute -- it is two of them, `value` then
/// `selector`, eight bytes in total. Sending four bytes gets `EINVAL`.
///
/// The kernel reads a request as `value & selector`, so a bit only takes
/// effect when it is set in both. [`Bitfield32::selected`] does that for you.
#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
pub struct Bitfield32 {
    pub value: u32,
    pub selector: u32,
}

impl Bitfield32 {
    /// Assert exactly these bits: both set and selected.
    pub fn set(bits: u32) -> Self {
        Self {
            value: bits,
            selector: bits,
        }
    }

    /// Select `bits` but assert they are clear.
    pub fn clear(bits: u32) -> Self {
        Self {
            value: 0,
            selector: bits,
        }
    }

    /// The bits that are both selected and set -- what the kernel acts on.
    pub fn selected(&self) -> u32 {
        self.value & self.selector
    }

    /// Whether a particular bit is selected and set.
    pub fn has(&self, bit: u8) -> bool {
        self.selected() & (1u32 << bit) != 0
    }

    pub(crate) const LEN: usize = 8;

    pub(crate) fn emit(&self, buffer: &mut [u8]) {
        buffer[..4].copy_from_slice(&self.value.to_ne_bytes());
        buffer[4..8].copy_from_slice(&self.selector.to_ne_bytes());
    }

    pub(crate) fn parse(payload: &[u8]) -> Result<Self, DecodeError> {
        if payload.len() < Self::LEN {
            return Err(DecodeError::from(format!(
                "a bitfield32 attribute is {} bytes, got {}",
                Self::LEN,
                payload.len()
            )));
        }
        Ok(Self {
            value: parse_u32(&payload[..4])?,
            selector: parse_u32(&payload[4..8])?,
        })
    }
}

/// Build a bitfield selecting one enum value, where the bit position is the
/// enum value itself.
///
/// devlink encodes reload limits this way: `DEVLINK_RELOAD_LIMIT_NO_RESET`
/// is `1`, so the bit asserted is `BIT(1)`, not the value `1`.
pub fn bit_of(enum_value: u8) -> u32 {
    1u32 << enum_value
}
