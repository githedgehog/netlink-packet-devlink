// SPDX-License-Identifier: MIT

use netlink_packet_core::{
    DecodeError, Emitable, NlasIterator, Parseable, ParseableParametrized,
};
use netlink_packet_generic::{GenlFamily, GenlHeader};

use crate::{constants::*, DevlinkAttr};

/// Define the command enum and its number mapping from one list, so a command
/// cannot be added to one half and forgotten in the other.
macro_rules! devlink_commands {
    ($(
        $(#[$meta:meta])*
        $variant:ident => $command:path,
    )*) => {
        /// A devlink command.
        ///
        /// Note the asymmetry documented at the crate root: a `Get` request is
        /// answered with the corresponding `New` for devices, ports and
        /// parameters, but with the same command for eswitch and info.
        #[derive(Debug, PartialEq, Eq, Clone, Copy)]
        #[cfg_attr(
            feature = "bolero",
            derive(bolero_generator::TypeGenerator)
        )]
        #[non_exhaustive]
        pub enum DevlinkCmd {
            $( $(#[$meta])* $variant, )*
            Other(u8),
        }

        impl From<DevlinkCmd> for u8 {
            fn from(value: DevlinkCmd) -> Self {
                match value {
                    $( DevlinkCmd::$variant => $command, )*
                    DevlinkCmd::Other(other) => other,
                }
            }
        }

        impl From<u8> for DevlinkCmd {
            fn from(value: u8) -> Self {
                match value {
                    $( $command => Self::$variant, )*
                    other => Self::Other(other),
                }
            }
        }
    };
}

devlink_commands! {
    /// Request the list of devlink instances. Answered with [`DevlinkCmd::New`].
    Get => DEVLINK_CMD_GET,
    /// Reply to [`DevlinkCmd::Get`], and the device notification.
    New => DEVLINK_CMD_NEW,
    Del => DEVLINK_CMD_DEL,
    /// Request ports. Answered with [`DevlinkCmd::PortNew`].
    PortGet => DEVLINK_CMD_PORT_GET,
    /// Reply to [`DevlinkCmd::PortGet`].
    PortNew => DEVLINK_CMD_PORT_NEW,
    PortDel => DEVLINK_CMD_PORT_DEL,
    /// Change a port: its type, or its function (hw_addr, state, caps).
    /// Needs CAP_NET_ADMIN.
    PortSet => DEVLINK_CMD_PORT_SET,
    PortSplit => DEVLINK_CMD_PORT_SPLIT,
    PortUnsplit => DEVLINK_CMD_PORT_UNSPLIT,
    /// Request the eswitch mode. Answered with the *same* command.
    EswitchGet => DEVLINK_CMD_ESWITCH_GET,
    /// Set the eswitch mode. Needs CAP_NET_ADMIN.
    EswitchSet => DEVLINK_CMD_ESWITCH_SET,
    /// Request parameters. Answered with [`DevlinkCmd::ParamNew`].
    ParamGet => DEVLINK_CMD_PARAM_GET,
    /// Set a parameter. Needs CAP_NET_ADMIN.
    ParamSet => DEVLINK_CMD_PARAM_SET,
    /// Reply to [`DevlinkCmd::ParamGet`], and the parameter notification.
    ParamNew => DEVLINK_CMD_PARAM_NEW,
    ParamDel => DEVLINK_CMD_PARAM_DEL,
    /// Request driver, board and firmware versions. Answered with the *same*
    /// command.
    InfoGet => DEVLINK_CMD_INFO_GET,
    /// Request the resource layout. Answered with the same command.
    ResourceDump => DEVLINK_CMD_RESOURCE_DUMP,
    /// Reload the driver. Needs CAP_NET_ADMIN. The kernel only sends a reply
    /// carrying `ReloadActionsPerformed` if the request named an action or a
    /// limit; otherwise it answers with a bare ack.
    Reload => DEVLINK_CMD_RELOAD,
    /// Request health reporters. Answered with the *same* command.
    HealthReporterGet => DEVLINK_CMD_HEALTH_REPORTER_GET,
    HealthReporterSet => DEVLINK_CMD_HEALTH_REPORTER_SET,
    /// Both the request to recover a reporter *and* the notification the
    /// kernel sends when a reporter's state changes. There is no
    /// `HEALTH_REPORTER_NEW`; this command does both jobs.
    HealthReporterRecover => DEVLINK_CMD_HEALTH_REPORTER_RECOVER,
    /// Ask a reporter what it knows. Answered with a `FMSG` tree.
    HealthReporterDiagnose => DEVLINK_CMD_HEALTH_REPORTER_DIAGNOSE,
    /// Read a stored dump. A *dump*, so the `FMSG` token stream may be split
    /// across several messages and has to be reassembled before parsing.
    HealthReporterDumpGet => DEVLINK_CMD_HEALTH_REPORTER_DUMP_GET,
    HealthReporterDumpClear => DEVLINK_CMD_HEALTH_REPORTER_DUMP_CLEAR,
    /// Fire a synthetic error, which really does run the recovery path.
    HealthReporterTest => DEVLINK_CMD_HEALTH_REPORTER_TEST,
    /// `devlink port function rate show`. Dumpable.
    RateGet => DEVLINK_CMD_RATE_GET,
    /// `devlink port function rate set`. Needs CAP_NET_ADMIN.
    RateSet => DEVLINK_CMD_RATE_SET,
    /// `devlink port function rate add` -- create a scheduling node.
    RateNew => DEVLINK_CMD_RATE_NEW,
    /// `devlink port function rate del`.
    RateDel => DEVLINK_CMD_RATE_DEL,

    // --- Packet traps ---
    /// Request packet traps. Answered with [`DevlinkCmd::TrapNew`], both for
    /// the dump and the single-trap form.
    TrapGet => DEVLINK_CMD_TRAP_GET,
    /// Change a trap's action. Needs CAP_NET_ADMIN.
    TrapSet => DEVLINK_CMD_TRAP_SET,
    /// Request trap groups. Answered with [`DevlinkCmd::TrapGroupNew`].
    TrapGroupGet => DEVLINK_CMD_TRAP_GROUP_GET,
    TrapGroupSet => DEVLINK_CMD_TRAP_GROUP_SET,
    /// Request trap policers. Answered with [`DevlinkCmd::TrapPolicerNew`].
    TrapPolicerGet => DEVLINK_CMD_TRAP_POLICER_GET,
    TrapPolicerSet => DEVLINK_CMD_TRAP_POLICER_SET,

    // --- Notification-only commands ---
    //
    // These never appear as requests here; the kernel sends them on the
    // `config` multicast group. Modelling them lets a monitor name what
    // changed instead of reporting `Other(63)`.
    RegionNew => DEVLINK_CMD_REGION_NEW,
    RegionDel => DEVLINK_CMD_REGION_DEL,
    /// A firmware flash began.
    FlashUpdate => DEVLINK_CMD_FLASH_UPDATE,
    /// A firmware flash finished, successfully or not.
    FlashUpdateEnd => DEVLINK_CMD_FLASH_UPDATE_END,
    /// Progress during a firmware flash. Carries
    /// [`DevlinkAttr::FlashUpdateStatusDone`] out of
    /// [`DevlinkAttr::FlashUpdateStatusTotal`].
    FlashUpdateStatus => DEVLINK_CMD_FLASH_UPDATE_STATUS,
    /// A packet trap was registered or its action changed.
    TrapNew => DEVLINK_CMD_TRAP_NEW,
    TrapDel => DEVLINK_CMD_TRAP_DEL,
    TrapGroupNew => DEVLINK_CMD_TRAP_GROUP_NEW,
    TrapGroupDel => DEVLINK_CMD_TRAP_GROUP_DEL,
    TrapPolicerNew => DEVLINK_CMD_TRAP_POLICER_NEW,
    TrapPolicerDel => DEVLINK_CMD_TRAP_POLICER_DEL,
    LinecardNew => DEVLINK_CMD_LINECARD_NEW,
    LinecardDel => DEVLINK_CMD_LINECARD_DEL,

    /// Restrict which notifications this socket receives. Needs no
    /// privilege; the filter is per-socket state, cleared by sending the
    /// command with no handle.
    NotifyFilterSet => DEVLINK_CMD_NOTIFY_FILTER_SET,
}

/// A devlink message: a command plus its attributes.
#[derive(Debug, PartialEq, Eq, Clone)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub struct DevlinkMessage {
    pub cmd: DevlinkCmd,
    pub attributes: Vec<DevlinkAttr>,
}

impl DevlinkMessage {
    pub fn new(cmd: DevlinkCmd, attributes: Vec<DevlinkAttr>) -> Self {
        Self { cmd, attributes }
    }

    /// A request carrying no attributes, for the dump forms.
    pub fn dump(cmd: DevlinkCmd) -> Self {
        Self::new(cmd, Vec::new())
    }

    /// Whether this value is the canonical representation of its bytes.
    pub fn is_canonical(&self) -> bool {
        let cmd_ok = match self.cmd {
            DevlinkCmd::Other(other) => {
                DevlinkCmd::from(other) == DevlinkCmd::Other(other)
            }
            _ => true,
        };
        cmd_ok && self.attributes.iter().all(DevlinkAttr::is_canonical)
    }
}

impl GenlFamily for DevlinkMessage {
    fn family_name() -> &'static str {
        DEVLINK_GENL_NAME
    }

    fn command(&self) -> u8 {
        self.cmd.into()
    }

    fn version(&self) -> u8 {
        DEVLINK_GENL_VERSION
    }
}

impl Emitable for DevlinkMessage {
    fn buffer_len(&self) -> usize {
        self.attributes.as_slice().buffer_len()
    }

    fn emit(&self, buffer: &mut [u8]) {
        self.attributes.as_slice().emit(buffer)
    }
}

impl ParseableParametrized<[u8], GenlHeader> for DevlinkMessage {
    fn parse_with_param(
        buffer: &[u8],
        header: GenlHeader,
    ) -> Result<Self, DecodeError> {
        let mut attributes = Vec::new();
        for nla in NlasIterator::new(buffer) {
            attributes.push(DevlinkAttr::parse(&nla?)?);
        }
        Ok(Self {
            cmd: header.cmd.into(),
            attributes,
        })
    }
}
