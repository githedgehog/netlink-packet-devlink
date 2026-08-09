// SPDX-License-Identifier: MIT

//! The attribute set nested inside `DEVLINK_ATTR_PORT_FUNCTION`.
//!
//! This is a **separate namespace** from [`crate::DevlinkAttr`], numbered from
//! 1 in its own right, and the kernel parses it with a distinct policy
//! (`devlink_function_nl_policy`). Decoding these children as `DevlinkAttr`
//! would silently read `HW_ADDR` as `BusName` and `STATE` as `DevName`, so
//! they get their own type.
//!
//! Most of the devlink nests do *not* work this way -- `INFO_VERSION_*`,
//! `PARAM_*` and friends all draw from the main attribute space. Port function
//! is the exception.

use netlink_packet_core::{
    parse_u32, parse_u8, DecodeError, DefaultNla, Nla, NlaBuffer, Parseable,
    NLA_TYPE_MASK,
};

use crate::{bitfield32::Bitfield32, constants::*};

/// Administrative state of a port function.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum FnState {
    Inactive,
    Active,
    Other(u8),
}

impl From<u8> for FnState {
    fn from(value: u8) -> Self {
        match value {
            DEVLINK_PORT_FN_STATE_INACTIVE => Self::Inactive,
            DEVLINK_PORT_FN_STATE_ACTIVE => Self::Active,
            other => Self::Other(other),
        }
    }
}

impl From<FnState> for u8 {
    fn from(value: FnState) -> Self {
        match value {
            FnState::Inactive => DEVLINK_PORT_FN_STATE_INACTIVE,
            FnState::Active => DEVLINK_PORT_FN_STATE_ACTIVE,
            FnState::Other(other) => other,
        }
    }
}

/// Operational state of a port function.
///
/// After deactivating a function, wait for this to reach `Detached` before
/// deleting the port.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum FnOpState {
    Detached,
    Attached,
    Other(u8),
}

impl From<u8> for FnOpState {
    fn from(value: u8) -> Self {
        match value {
            DEVLINK_PORT_FN_OPSTATE_DETACHED => Self::Detached,
            DEVLINK_PORT_FN_OPSTATE_ATTACHED => Self::Attached,
            other => Self::Other(other),
        }
    }
}

impl From<FnOpState> for u8 {
    fn from(value: FnOpState) -> Self {
        match value {
            FnOpState::Detached => DEVLINK_PORT_FN_OPSTATE_DETACHED,
            FnOpState::Attached => DEVLINK_PORT_FN_OPSTATE_ATTACHED,
            FnOpState::Other(other) => other,
        }
    }
}

/// The capabilities a port function can advertise or be granted.
///
/// These are bit *positions* inside the `Caps` bitfield32, not values.
#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub struct FnCaps {
    pub roce: bool,
    pub migratable: bool,
    /// IPsec crypto offload: the device does the cipher, the host does the
    /// packet processing.
    pub ipsec_crypto: bool,
    /// IPsec full packet offload: the device does the whole transform.
    pub ipsec_packet: bool,
}

impl FnCaps {
    /// The bits this set represents.
    pub fn mask(&self) -> u32 {
        let mut mask = 0;
        for (on, bit) in [
            (self.roce, DEVLINK_PORT_FN_ATTR_CAP_ROCE_BIT),
            (self.migratable, DEVLINK_PORT_FN_ATTR_CAP_MIGRATABLE_BIT),
            (self.ipsec_crypto, DEVLINK_PORT_FN_ATTR_CAP_IPSEC_CRYPTO_BIT),
            (self.ipsec_packet, DEVLINK_PORT_FN_ATTR_CAP_IPSEC_PACKET_BIT),
        ] {
            if on {
                mask |= 1u32 << bit;
            }
        }
        mask
    }

    /// Read a bitfield's *selected and set* bits as capabilities.
    pub fn from_bitfield(bits: Bitfield32) -> Self {
        Self {
            roce: bits.has(DEVLINK_PORT_FN_ATTR_CAP_ROCE_BIT),
            migratable: bits.has(DEVLINK_PORT_FN_ATTR_CAP_MIGRATABLE_BIT),
            ipsec_crypto: bits.has(DEVLINK_PORT_FN_ATTR_CAP_IPSEC_CRYPTO_BIT),
            ipsec_packet: bits.has(DEVLINK_PORT_FN_ATTR_CAP_IPSEC_PACKET_BIT),
        }
    }

    /// Build a bitfield that sets exactly the capabilities in `self` and
    /// clears the ones in `also_select`.
    ///
    /// The kernel acts on `value & selector`, so a capability you want turned
    /// *off* still has to be selected -- otherwise the request says nothing
    /// about it and it keeps its current value.
    pub fn to_bitfield(self, also_select: FnCaps) -> Bitfield32 {
        Bitfield32 {
            value: self.mask(),
            selector: self.mask() | also_select.mask(),
        }
    }
}

/// One attribute of a port function.
#[derive(Debug, PartialEq, Eq, Clone)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum PortFunctionAttr {
    /// MAC address of the function.
    HwAddr(Vec<u8>),
    State(FnState),
    /// Read-only: whether the driver is attached.
    OpState(FnOpState),
    /// Capabilities, as a bitfield32.
    Caps(Bitfield32),
    MaxIoEqs(u32),
    Other(#[cfg_attr(feature = "bolero", generator(default_nla()))] DefaultNla),
}

#[cfg(feature = "bolero")]
fn default_nla() -> impl bolero_generator::ValueGenerator<Output = DefaultNla> {
    use bolero_generator::{produce, ValueGenerator};
    (produce::<u16>(), produce::<Vec<u8>>())
        .map_gen(|(kind, value)| DefaultNla::new(kind, value))
}

const MODELLED_KINDS: &[u16] = &[
    DEVLINK_PORT_FUNCTION_ATTR_HW_ADDR,
    DEVLINK_PORT_FN_ATTR_STATE,
    DEVLINK_PORT_FN_ATTR_OPSTATE,
    DEVLINK_PORT_FN_ATTR_CAPS,
    DEVLINK_PORT_FN_ATTR_MAX_IO_EQS,
];

impl PortFunctionAttr {
    /// Whether this value is the canonical representation of its bytes.
    pub fn is_canonical(&self) -> bool {
        match self {
            Self::Other(nla) => {
                nla.kind() & !NLA_TYPE_MASK == 0
                    && !MODELLED_KINDS.contains(&nla.kind())
            }
            Self::State(v) => FnState::from(u8::from(*v)) == *v,
            Self::OpState(v) => FnOpState::from(u8::from(*v)) == *v,
            _ => true,
        }
    }

    pub fn models_kind(kind: u16) -> bool {
        MODELLED_KINDS.contains(&kind)
    }
}

impl Nla for PortFunctionAttr {
    fn value_len(&self) -> usize {
        match self {
            Self::State(_) | Self::OpState(_) => 1,
            Self::MaxIoEqs(_) => 4,
            Self::Caps(_) => Bitfield32::LEN,
            Self::HwAddr(v) => v.len(),
            Self::Other(nla) => nla.value_len(),
        }
    }

    fn kind(&self) -> u16 {
        match self {
            Self::HwAddr(_) => DEVLINK_PORT_FUNCTION_ATTR_HW_ADDR,
            Self::State(_) => DEVLINK_PORT_FN_ATTR_STATE,
            Self::OpState(_) => DEVLINK_PORT_FN_ATTR_OPSTATE,
            Self::Caps(_) => DEVLINK_PORT_FN_ATTR_CAPS,
            Self::MaxIoEqs(_) => DEVLINK_PORT_FN_ATTR_MAX_IO_EQS,
            Self::Other(nla) => nla.kind(),
        }
    }

    fn emit_value(&self, buffer: &mut [u8]) {
        match self {
            Self::State(v) => buffer[0] = u8::from(*v),
            Self::OpState(v) => buffer[0] = u8::from(*v),
            Self::MaxIoEqs(v) => buffer[..4].copy_from_slice(&v.to_ne_bytes()),
            Self::Caps(v) => v.emit(buffer),
            Self::HwAddr(v) => buffer[..v.len()].copy_from_slice(v),
            Self::Other(nla) => nla.emit_value(buffer),
        }
    }
}

impl<'a, T: AsRef<[u8]> + ?Sized> Parseable<NlaBuffer<&'a T>>
    for PortFunctionAttr
{
    fn parse(buf: &NlaBuffer<&'a T>) -> Result<Self, DecodeError> {
        let payload = buf.value();
        Ok(match buf.kind() {
            DEVLINK_PORT_FUNCTION_ATTR_HW_ADDR => {
                Self::HwAddr(payload.to_vec())
            }
            DEVLINK_PORT_FN_ATTR_STATE => {
                Self::State(parse_u8(payload)?.into())
            }
            DEVLINK_PORT_FN_ATTR_OPSTATE => {
                Self::OpState(parse_u8(payload)?.into())
            }
            DEVLINK_PORT_FN_ATTR_CAPS => {
                Self::Caps(Bitfield32::parse(payload)?)
            }
            DEVLINK_PORT_FN_ATTR_MAX_IO_EQS => {
                Self::MaxIoEqs(parse_u32(payload)?)
            }
            _ => Self::Other(DefaultNla::parse(buf)?),
        })
    }
}
