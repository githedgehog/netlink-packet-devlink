// SPDX-License-Identifier: MIT

//! Packet types for the `devlink` generic netlink family.
//!
//! Unlike rtnetlink or RDMA netlink, devlink is a *generic netlink* family:
//! it has no fixed protocol number, and its family id is resolved at runtime
//! by asking the controller for `"devlink"`. That resolution is
//! [`netlink_packet_generic`]'s job; this crate provides the payload.
//!
//! # Requests and replies use different commands
//!
//! A devlink query is not echoed back the way an RDMA nldev one is. The kernel
//! answers `GET` with `NEW`:
//!
//! | request | reply |
//! | --- | --- |
//! | `DEVLINK_CMD_GET` | `DEVLINK_CMD_NEW` |
//! | `DEVLINK_CMD_PORT_GET` | `DEVLINK_CMD_PORT_NEW` |
//! | `DEVLINK_CMD_PARAM_GET` | `DEVLINK_CMD_PARAM_NEW` |
//! | `DEVLINK_CMD_ESWITCH_GET` | `DEVLINK_CMD_ESWITCH_GET` |
//! | `DEVLINK_CMD_INFO_GET` | `DEVLINK_CMD_INFO_GET` |
//!
//! The last two answer with the command they were asked with; the first three
//! do not. Getting this wrong means nothing parses, so each modelled command
//! documents its reply.
//!
//! # Scope
//!
//! Devices, ports and port functions, eswitch, parameters, firmware versions,
//! reload, health reporters, rate objects, packet traps and the notification
//! commands. Everything else round-trips through [`DevlinkAttr::Other`].
//!
//! # Nests with their own numbering
//!
//! Most devlink nests draw from the main attribute space, so their children
//! decode as [`DevlinkAttr`]. Three do not, and each gets its own type:
//!
//! | nest | module | numbered from |
//! | --- | --- | --- |
//! | `PORT_FUNCTION` | [`port_function`] | 1 |
//! | `STATS` | [`stats`] | 0 |
//! | `TRAP_METADATA` | [`trap_metadata`] | 0 |
//!
//! Decoding those with [`DevlinkAttr`] does not just mislabel a field, it
//! reads a `u64` as a string.

pub mod bitfield32;
pub mod constants;
pub mod nlas;
pub mod port_function;
pub mod stats;
pub mod trap_metadata;

mod message;

pub use self::bitfield32::{bit_of, Bitfield32};
pub use self::message::{DevlinkCmd, DevlinkMessage};
pub use self::nlas::DevlinkAttr;
pub use self::port_function::{FnCaps, FnOpState, FnState, PortFunctionAttr};
pub use self::stats::StatsAttr;
pub use self::trap_metadata::TrapMetadataAttr;
