// SPDX-License-Identifier: MIT

//! The attribute set nested inside `DEVLINK_ATTR_STATS`.
//!
//! Like [`crate::port_function`] this is a **separate namespace** with its own
//! numbering -- and unlike port function, it starts at *zero*:
//!
//! ```text
//! DEVLINK_ATTR_STATS_RX_PACKETS = 0
//! DEVLINK_ATTR_STATS_RX_BYTES   = 1
//! DEVLINK_ATTR_STATS_RX_DROPPED = 2
//! ```
//!
//! So a child of kind 1 is a `u64` of received bytes, while kind 1 in the main
//! namespace is `DEVLINK_ATTR_BUS_NAME`, a string. Decoding these as
//! [`crate::DevlinkAttr`] does not merely mislabel them, it tries to read a
//! `u64` as a NUL-terminated string.
//!
//! The kernel writes the counters with `nla_put_u64_64bit(..,
//! DEVLINK_ATTR_PAD)`, so a zero-length attribute of kind 61 -- a value from
//! the *main* namespace, used purely as alignment padding -- appears among
//! them. It has no meaning and falls through to [`StatsAttr::Other`].

use netlink_packet_core::{
    parse_u64, DecodeError, DefaultNla, Nla, NlaBuffer, Parseable,
    NLA_TYPE_MASK,
};

use crate::constants::*;

/// One counter from a `DEVLINK_ATTR_STATS` nest.
///
/// Traps, trap groups and trap policers all report through this same set,
/// though a policer only ever fills `RxDropped`.
#[derive(Debug, PartialEq, Eq, Clone)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum StatsAttr {
    RxPackets(u64),
    RxBytes(u64),
    /// Packets the device dropped rather than delivering. For a policer this
    /// is the only counter that is filled in.
    RxDropped(u64),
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
    DEVLINK_ATTR_STATS_RX_PACKETS,
    DEVLINK_ATTR_STATS_RX_BYTES,
    DEVLINK_ATTR_STATS_RX_DROPPED,
];

impl StatsAttr {
    /// Whether this value is the canonical representation of its bytes.
    pub fn is_canonical(&self) -> bool {
        match self {
            Self::Other(nla) => {
                nla.kind() & !NLA_TYPE_MASK == 0
                    && !MODELLED_KINDS.contains(&nla.kind())
            }
            _ => true,
        }
    }

    pub fn models_kind(kind: u16) -> bool {
        MODELLED_KINDS.contains(&kind)
    }
}

impl Nla for StatsAttr {
    fn value_len(&self) -> usize {
        match self {
            Self::RxPackets(_) | Self::RxBytes(_) | Self::RxDropped(_) => 8,
            Self::Other(nla) => nla.value_len(),
        }
    }

    fn kind(&self) -> u16 {
        match self {
            Self::RxPackets(_) => DEVLINK_ATTR_STATS_RX_PACKETS,
            Self::RxBytes(_) => DEVLINK_ATTR_STATS_RX_BYTES,
            Self::RxDropped(_) => DEVLINK_ATTR_STATS_RX_DROPPED,
            Self::Other(nla) => nla.kind(),
        }
    }

    fn emit_value(&self, buffer: &mut [u8]) {
        match self {
            Self::RxPackets(v) | Self::RxBytes(v) | Self::RxDropped(v) => {
                buffer[..8].copy_from_slice(&v.to_ne_bytes())
            }
            Self::Other(nla) => nla.emit_value(buffer),
        }
    }
}

impl<'a, T: AsRef<[u8]> + ?Sized> Parseable<NlaBuffer<&'a T>> for StatsAttr {
    fn parse(buf: &NlaBuffer<&'a T>) -> Result<Self, DecodeError> {
        let payload = buf.value();
        Ok(match buf.kind() {
            DEVLINK_ATTR_STATS_RX_PACKETS => {
                Self::RxPackets(parse_u64(payload)?)
            }
            DEVLINK_ATTR_STATS_RX_BYTES => Self::RxBytes(parse_u64(payload)?),
            DEVLINK_ATTR_STATS_RX_DROPPED => {
                Self::RxDropped(parse_u64(payload)?)
            }
            _ => Self::Other(DefaultNla::parse(buf)?),
        })
    }
}
