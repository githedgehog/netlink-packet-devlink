// SPDX-License-Identifier: MIT

//! The attribute set nested inside `DEVLINK_ATTR_TRAP_METADATA`.
//!
//! A third **separate namespace**, numbered from zero like [`crate::stats`]:
//!
//! ```text
//! DEVLINK_ATTR_TRAP_METADATA_TYPE_IN_PORT   = 0
//! DEVLINK_ATTR_TRAP_METADATA_TYPE_FA_COOKIE = 1
//! ```
//!
//! Every member is a **flag**: presence is the value, and the payload is
//! empty. The nest says what a trap is *capable* of reporting alongside a
//! trapped packet, not what it reported. It is read-only -- the kernel has no
//! way to be told about metadata.

use netlink_packet_core::{
    DecodeError, DefaultNla, Nla, NlaBuffer, Parseable, NLA_TYPE_MASK,
};

use crate::constants::*;

/// One metadata capability a trap advertises.
#[derive(Debug, PartialEq, Eq, Clone)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum TrapMetadataAttr {
    /// The trap can report which port the packet arrived on.
    InPort,
    /// The trap can report the flow action cookie that matched.
    FaCookie,
    Other(#[cfg_attr(feature = "bolero", generator(default_nla()))] DefaultNla),
}

/// `DefaultNla` cannot implement `TypeGenerator` in its own crate.
#[cfg(feature = "bolero")]
fn default_nla() -> impl bolero_generator::ValueGenerator<Output = DefaultNla> {
    use bolero_generator::{produce, ValueGenerator};
    (produce::<u16>(), produce::<Vec<u8>>())
        .map_gen(|(kind, value)| DefaultNla::new(kind, value))
}

const MODELLED_KINDS: &[u16] = &[
    DEVLINK_ATTR_TRAP_METADATA_TYPE_IN_PORT,
    DEVLINK_ATTR_TRAP_METADATA_TYPE_FA_COOKIE,
];

impl TrapMetadataAttr {
    /// Whether this value is the canonical representation of its bytes.
    pub fn is_canonical(&self) -> bool {
        match self {
            Self::Other(nla) => {
                nla.kind() & !NLA_TYPE_MASK == 0
                    && !MODELLED_KINDS.contains(&nla.kind())
                    // A flag namespace: anything with a payload is not one of
                    // ours, but an unknown *flag* still round-trips.
                    && nla.value_len() == 0
            }
            _ => true,
        }
    }

    pub fn models_kind(kind: u16) -> bool {
        MODELLED_KINDS.contains(&kind)
    }
}

impl Nla for TrapMetadataAttr {
    fn value_len(&self) -> usize {
        match self {
            // A flag's presence is its value.
            Self::InPort | Self::FaCookie => 0,
            Self::Other(nla) => nla.value_len(),
        }
    }

    fn kind(&self) -> u16 {
        match self {
            Self::InPort => DEVLINK_ATTR_TRAP_METADATA_TYPE_IN_PORT,
            Self::FaCookie => DEVLINK_ATTR_TRAP_METADATA_TYPE_FA_COOKIE,
            Self::Other(nla) => nla.kind(),
        }
    }

    fn emit_value(&self, buffer: &mut [u8]) {
        match self {
            Self::InPort | Self::FaCookie => {}
            Self::Other(nla) => nla.emit_value(buffer),
        }
    }
}

impl<'a, T: AsRef<[u8]> + ?Sized> Parseable<NlaBuffer<&'a T>>
    for TrapMetadataAttr
{
    fn parse(buf: &NlaBuffer<&'a T>) -> Result<Self, DecodeError> {
        Ok(match buf.kind() {
            DEVLINK_ATTR_TRAP_METADATA_TYPE_IN_PORT
                if buf.value().is_empty() =>
            {
                Self::InPort
            }
            DEVLINK_ATTR_TRAP_METADATA_TYPE_FA_COOKIE
                if buf.value().is_empty() =>
            {
                Self::FaCookie
            }
            _ => Self::Other(DefaultNla::parse(buf)?),
        })
    }
}
