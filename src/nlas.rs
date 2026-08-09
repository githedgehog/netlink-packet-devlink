// SPDX-License-Identifier: MIT

//! devlink attributes.

use netlink_packet_core::{
    parse_string, parse_u16, parse_u32, parse_u64, parse_u8, DecodeError,
    DefaultNla, Emitable, Nla, NlaBuffer, NlasIterator, Parseable,
    NLA_F_NESTED, NLA_TYPE_MASK,
};

use crate::{
    bitfield32::Bitfield32, constants::*, port_function::PortFunctionAttr,
    stats::StatsAttr, trap_metadata::TrapMetadataAttr,
};

/// Maximum depth of nested attributes this parser will follow.
///
/// devlink nests two or three deep in the areas modelled here; the cap exists
/// so untrusted input cannot drive unbounded recursion. See the equivalent
/// note in `netlink-packet-rdma`.
pub const MAX_NESTING_DEPTH: usize = 8;

/// eswitch mode, `enum devlink_eswitch_mode`.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum EswitchMode {
    /// Legacy SR-IOV: VFs are bridged by the firmware.
    Legacy,
    /// Switchdev: each VF gets a representor netdevice and forwarding is
    /// programmed from the host.
    SwitchDev,
    Other(u16),
}

impl From<u16> for EswitchMode {
    fn from(value: u16) -> Self {
        match value {
            DEVLINK_ESWITCH_MODE_LEGACY => Self::Legacy,
            DEVLINK_ESWITCH_MODE_SWITCHDEV => Self::SwitchDev,
            other => Self::Other(other),
        }
    }
}

impl From<EswitchMode> for u16 {
    fn from(value: EswitchMode) -> Self {
        match value {
            EswitchMode::Legacy => DEVLINK_ESWITCH_MODE_LEGACY,
            EswitchMode::SwitchDev => DEVLINK_ESWITCH_MODE_SWITCHDEV,
            EswitchMode::Other(other) => other,
        }
    }
}

/// The declared type of a parameter's value, `enum devlink_param_type`.
///
/// Needed to interpret [`DevlinkAttr::ParamValueData`], whose encoding carries
/// no type of its own.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum ParamType {
    U8,
    U16,
    U32,
    U64,
    String,
    /// Spelled `DEVLINK_PARAM_TYPE_BOOL` in the kernel; the wire value is the
    /// `FLAG` one.
    Bool,
    Other(u8),
}

impl From<u8> for ParamType {
    fn from(value: u8) -> Self {
        match value {
            DEVLINK_PARAM_TYPE_U8 => Self::U8,
            DEVLINK_PARAM_TYPE_U16 => Self::U16,
            DEVLINK_PARAM_TYPE_U32 => Self::U32,
            DEVLINK_PARAM_TYPE_U64 => Self::U64,
            DEVLINK_PARAM_TYPE_STRING => Self::String,
            DEVLINK_PARAM_TYPE_BOOL => Self::Bool,
            other => Self::Other(other),
        }
    }
}

impl From<ParamType> for u8 {
    fn from(value: ParamType) -> Self {
        match value {
            ParamType::U8 => DEVLINK_PARAM_TYPE_U8,
            ParamType::U16 => DEVLINK_PARAM_TYPE_U16,
            ParamType::U32 => DEVLINK_PARAM_TYPE_U32,
            ParamType::U64 => DEVLINK_PARAM_TYPE_U64,
            ParamType::String => DEVLINK_PARAM_TYPE_STRING,
            ParamType::Bool => DEVLINK_PARAM_TYPE_BOOL,
            ParamType::Other(other) => other,
        }
    }
}

/// When a parameter value takes effect, `enum devlink_param_cmode`.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum ParamCmode {
    /// Takes effect immediately.
    Runtime,
    /// Takes effect after the driver reinitialises.
    Driverinit,
    /// Takes effect after a hardware reset.
    Permanent,
    Other(u8),
}

impl From<u8> for ParamCmode {
    fn from(value: u8) -> Self {
        match value {
            DEVLINK_PARAM_CMODE_RUNTIME => Self::Runtime,
            DEVLINK_PARAM_CMODE_DRIVERINIT => Self::Driverinit,
            DEVLINK_PARAM_CMODE_PERMANENT => Self::Permanent,
            other => Self::Other(other),
        }
    }
}

impl From<ParamCmode> for u8 {
    fn from(value: ParamCmode) -> Self {
        match value {
            ParamCmode::Runtime => DEVLINK_PARAM_CMODE_RUNTIME,
            ParamCmode::Driverinit => DEVLINK_PARAM_CMODE_DRIVERINIT,
            ParamCmode::Permanent => DEVLINK_PARAM_CMODE_PERMANENT,
            ParamCmode::Other(other) => other,
        }
    }
}

/// What a reload should do, `enum devlink_reload_action`.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum ReloadAction {
    /// Re-instantiate the driver's entities. This is what makes a
    /// `driverinit` parameter take effect, and the default if none is given.
    DriverReinit,
    /// Activate firmware that was previously stored on the device.
    FwActivate,
    Other(u8),
}

impl From<u8> for ReloadAction {
    fn from(value: u8) -> Self {
        match value {
            DEVLINK_RELOAD_ACTION_DRIVER_REINIT => Self::DriverReinit,
            DEVLINK_RELOAD_ACTION_FW_ACTIVATE => Self::FwActivate,
            other => Self::Other(other),
        }
    }
}

impl From<ReloadAction> for u8 {
    fn from(value: ReloadAction) -> Self {
        match value {
            ReloadAction::DriverReinit => DEVLINK_RELOAD_ACTION_DRIVER_REINIT,
            ReloadAction::FwActivate => DEVLINK_RELOAD_ACTION_FW_ACTIVATE,
            ReloadAction::Other(other) => other,
        }
    }
}

/// A constraint on how a reload may be performed,
/// `enum devlink_reload_limit`.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum ReloadLimit {
    /// No reset, no downtime, no link flap, no configuration lost.
    NoReset,
    Other(u8),
}

impl From<u8> for ReloadLimit {
    fn from(value: u8) -> Self {
        match value {
            DEVLINK_RELOAD_LIMIT_NO_RESET => Self::NoReset,
            other => Self::Other(other),
        }
    }
}

impl From<ReloadLimit> for u8 {
    fn from(value: ReloadLimit) -> Self {
        match value {
            ReloadLimit::NoReset => DEVLINK_RELOAD_LIMIT_NO_RESET,
            ReloadLimit::Other(other) => other,
        }
    }
}

/// Health reporter state, `enum devlink_health_reporter_state`.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum HealthState {
    Healthy,
    Error,
    Other(u8),
}

impl From<u8> for HealthState {
    fn from(value: u8) -> Self {
        match value {
            DEVLINK_HEALTH_REPORTER_STATE_HEALTHY => Self::Healthy,
            DEVLINK_HEALTH_REPORTER_STATE_ERROR => Self::Error,
            other => Self::Other(other),
        }
    }
}

impl From<HealthState> for u8 {
    fn from(value: HealthState) -> Self {
        match value {
            HealthState::Healthy => DEVLINK_HEALTH_REPORTER_STATE_HEALTHY,
            HealthState::Error => DEVLINK_HEALTH_REPORTER_STATE_ERROR,
            HealthState::Other(other) => other,
        }
    }
}

/// Whether a rate object is a leaf (a port) or an internal scheduling node.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum RateType {
    /// A port's own rate object.
    Leaf,
    /// A named scheduling node that leaves or other nodes hang off.
    Node,
    Other(u16),
}

impl From<u16> for RateType {
    fn from(value: u16) -> Self {
        match value {
            DEVLINK_RATE_TYPE_LEAF => Self::Leaf,
            DEVLINK_RATE_TYPE_NODE => Self::Node,
            other => Self::Other(other),
        }
    }
}

impl From<RateType> for u16 {
    fn from(value: RateType) -> Self {
        match value {
            RateType::Leaf => DEVLINK_RATE_TYPE_LEAF,
            RateType::Node => DEVLINK_RATE_TYPE_NODE,
            RateType::Other(other) => other,
        }
    }
}

/// What the hardware does with a packet a trap matches,
/// `enum devlink_trap_action`.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum TrapAction {
    /// Drop it silently; the CPU never sees it.
    Drop,
    /// Punt it to the CPU and do not forward it.
    Trap,
    /// Punt a copy to the CPU and forward the original.
    Mirror,
    Other(u8),
}

impl From<u8> for TrapAction {
    fn from(value: u8) -> Self {
        match value {
            DEVLINK_TRAP_ACTION_DROP => Self::Drop,
            DEVLINK_TRAP_ACTION_TRAP => Self::Trap,
            DEVLINK_TRAP_ACTION_MIRROR => Self::Mirror,
            other => Self::Other(other),
        }
    }
}

impl From<TrapAction> for u8 {
    fn from(value: TrapAction) -> Self {
        match value {
            TrapAction::Drop => DEVLINK_TRAP_ACTION_DROP,
            TrapAction::Trap => DEVLINK_TRAP_ACTION_TRAP,
            TrapAction::Mirror => DEVLINK_TRAP_ACTION_MIRROR,
            TrapAction::Other(other) => other,
        }
    }
}

/// Why a trap exists, `enum devlink_trap_type`.
///
/// This is fixed by the driver and read-only; only the *action* can be
/// changed, and only for `Drop` traps.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum TrapType {
    /// The packet was dropped for a reason worth reporting.
    Drop,
    /// The packet hit an exception in the forwarding path.
    Exception,
    /// Control-plane traffic that must reach the CPU.
    Control,
    Other(u8),
}

impl From<u8> for TrapType {
    fn from(value: u8) -> Self {
        match value {
            DEVLINK_TRAP_TYPE_DROP => Self::Drop,
            DEVLINK_TRAP_TYPE_EXCEPTION => Self::Exception,
            DEVLINK_TRAP_TYPE_CONTROL => Self::Control,
            other => Self::Other(other),
        }
    }
}

impl From<TrapType> for u8 {
    fn from(value: TrapType) -> Self {
        match value {
            TrapType::Drop => DEVLINK_TRAP_TYPE_DROP,
            TrapType::Exception => DEVLINK_TRAP_TYPE_EXCEPTION,
            TrapType::Control => DEVLINK_TRAP_TYPE_CONTROL,
            TrapType::Other(other) => other,
        }
    }
}

/// The type of a dynamically-typed value, `enum devlink_var_attr_type`.
///
/// This is the same wire enum as [`ParamType`], which models the subset a
/// *parameter* may be. Formatted messages use more of it -- notably
/// [`VarType::Binary`], which no parameter can hold -- so it gets its own
/// type rather than making every FMSG value that is not a parameter type read
/// as `Other`.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum VarType {
    U8,
    U16,
    U32,
    U64,
    String,
    /// Presence is the value; the payload is empty.
    Flag,
    NulString,
    Binary,
    Other(u8),
}

impl From<u8> for VarType {
    fn from(value: u8) -> Self {
        match value {
            DEVLINK_VAR_ATTR_TYPE_U8 => Self::U8,
            DEVLINK_VAR_ATTR_TYPE_U16 => Self::U16,
            DEVLINK_VAR_ATTR_TYPE_U32 => Self::U32,
            DEVLINK_VAR_ATTR_TYPE_U64 => Self::U64,
            DEVLINK_VAR_ATTR_TYPE_STRING => Self::String,
            DEVLINK_VAR_ATTR_TYPE_FLAG => Self::Flag,
            DEVLINK_VAR_ATTR_TYPE_NUL_STRING => Self::NulString,
            DEVLINK_VAR_ATTR_TYPE_BINARY => Self::Binary,
            other => Self::Other(other),
        }
    }
}

impl From<VarType> for u8 {
    fn from(value: VarType) -> Self {
        match value {
            VarType::U8 => DEVLINK_VAR_ATTR_TYPE_U8,
            VarType::U16 => DEVLINK_VAR_ATTR_TYPE_U16,
            VarType::U32 => DEVLINK_VAR_ATTR_TYPE_U32,
            VarType::U64 => DEVLINK_VAR_ATTR_TYPE_U64,
            VarType::String => DEVLINK_VAR_ATTR_TYPE_STRING,
            VarType::Flag => DEVLINK_VAR_ATTR_TYPE_FLAG,
            VarType::NulString => DEVLINK_VAR_ATTR_TYPE_NUL_STRING,
            VarType::Binary => DEVLINK_VAR_ATTR_TYPE_BINARY,
            VarType::Other(other) => other,
        }
    }
}

/// A devlink attribute.
///
/// Only the read-only areas are modelled; everything else falls through to
/// [`DevlinkAttr::Other`] and is preserved byte for byte.
#[derive(Debug, PartialEq, Eq, Clone)]
#[cfg_attr(feature = "bolero", derive(bolero_generator::TypeGenerator))]
#[non_exhaustive]
pub enum DevlinkAttr {
    // --- Handle: every devlink object is addressed by bus + device ---
    /// Bus the device sits on, e.g. `pci`.
    BusName(String),
    /// Device address on that bus, e.g. `0000:02:00.0`.
    DevName(String),
    PortIndex(u32),

    // --- Port ---
    PortType(u16),
    PortDesiredType(u16),
    PortNetdevIfindex(u32),
    PortNetdevName(String),
    PortIbdevName(String),
    PortSplitCount(u32),
    PortSplitGroup(u32),
    PortFlavour(u16),
    PortNumber(u32),
    PortSplitSubportNumber(u32),
    PortLanes(u32),
    PortSplittable(u8),
    PortExternal(u8),
    PortControllerNumber(u32),
    PortPciPfNumber(u16),
    PortPciVfNumber(u16),
    PortPciSfNumber(u32),
    /// Port function settings.
    ///
    /// The children use their *own* attribute namespace, not the main devlink
    /// one -- see [`crate::port_function`].
    PortFunction(
        #[cfg_attr(feature = "bolero", generator(port_fn_leaves()))]
        Vec<PortFunctionAttr>,
    ),

    // --- eswitch ---
    EswitchMode(EswitchMode),
    EswitchInlineMode(u8),
    EswitchEncapMode(u8),

    // --- Parameters ---
    /// Nested table of parameter descriptions.
    Param(
        #[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>,
    ),
    ParamName(String),
    /// Present when the parameter is one of the generic, cross-driver ones.
    ParamGeneric(bool),
    ParamType(ParamType),
    /// Nested list of [`DevlinkAttr::ParamValue`].
    ParamValuesList(
        #[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>,
    ),
    ParamValue(
        #[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>,
    ),
    /// The value itself, kept as raw bytes.
    ///
    /// The wire encoding carries no type: a flag is zero-length, and the
    /// integer widths are indistinguishable from short strings. Interpret it
    /// with the sibling [`DevlinkAttr::ParamType`].
    ParamValueData(Vec<u8>),
    ParamValueCmode(ParamCmode),

    // --- Firmware and board information ---
    InfoDriverName(String),
    InfoSerialNumber(String),
    /// Versions that cannot change, e.g. the ASIC identity.
    InfoVersionFixed(
        #[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>,
    ),
    /// Versions currently running.
    InfoVersionRunning(
        #[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>,
    ),
    /// Versions stored on the device, activated at the next reset.
    InfoVersionStored(
        #[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>,
    ),
    InfoVersionName(String),
    InfoVersionValue(String),
    InfoBoardSerialNumber(String),

    // --- Rate objects (QoS scheduling) ---
    RateType(RateType),
    /// Guaranteed share, bytes per second.
    RateTxShare(u64),
    /// Ceiling, bytes per second.
    RateTxMax(u64),
    /// Name of this scheduling node.
    RateNodeName(String),
    /// Name of the parent node this object hangs off.
    RateParentNodeName(String),
    RateTxPriority(u32),
    RateTxWeight(u32),
    /// Nested per-traffic-class bandwidth shares.
    RateTcBws(
        #[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>,
    ),

    // --- Reload ---
    /// Set when the last reload failed and the device is left inoperative.
    ReloadFailed(u8),
    ReloadAction(ReloadAction),
    /// Which actions the kernel actually performed, as a bitfield of
    /// `enum devlink_reload_action` positions.
    ReloadActionsPerformed(Bitfield32),
    /// Constraints on the reload, as a bitfield of `enum devlink_reload_limit`
    /// positions. The kernel accepts exactly one selected bit.
    ReloadLimits(Bitfield32),
    ReloadStats(
        #[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>,
    ),
    ReloadStatsEntry(
        #[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>,
    ),
    /// PID of a process whose network namespace the device should move to.
    NetnsPid(u32),
    /// File descriptor of the target network namespace.
    NetnsFd(u32),
    /// Id of the target network namespace, as seen by the caller.
    NetnsId(u32),
    ReloadStatsLimit(u8),
    ReloadStatsValue(u32),
    RemoteReloadStats(
        #[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>,
    ),
    ReloadActionInfo(
        #[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>,
    ),
    ReloadActionStats(
        #[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>,
    ),

    // --- Health reporters ---
    HealthReporter(
        #[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>,
    ),
    HealthReporterName(String),
    HealthReporterState(HealthState),
    HealthReporterErrCount(u64),
    HealthReporterRecoverCount(u64),
    HealthReporterDumpTs(u64),
    HealthReporterDumpTsNs(u64),
    HealthReporterGracefulPeriod(u64),
    HealthReporterAutoRecover(u8),
    HealthReporterAutoDump(u8),

    // --- Packet traps ---
    TrapName(String),
    /// What the hardware does with a matching packet.
    TrapAction(TrapAction),
    /// Why the trap exists. Read-only.
    TrapType(TrapType),
    /// Present when the trap is one of the generic, cross-driver ones.
    TrapGeneric(bool),
    /// What the trap can report alongside a trapped packet.
    ///
    /// The children use their *own* attribute namespace -- see
    /// [`crate::trap_metadata`].
    TrapMetadata(
        #[cfg_attr(feature = "bolero", generator(metadata_leaves()))]
        Vec<TrapMetadataAttr>,
    ),
    TrapGroupName(String),
    TrapPolicerId(u32),
    /// Packets per second the policer admits.
    TrapPolicerRate(u64),
    /// Burst size, in packets.
    TrapPolicerBurst(u64),

    /// Receive counters, reported by traps, trap groups and trap policers.
    ///
    /// The children use their *own* attribute namespace -- see
    /// [`crate::stats`].
    Stats(
        #[cfg_attr(feature = "bolero", generator(stats_leaves()))]
        Vec<StatsAttr>,
    ),

    // --- Formatted messages (health diagnose and dump) ---
    /// A formatted message: a flat stream of the tokens below, which
    /// reconstructs into a tree. See the `devlink` crate's `Fmsg` type.
    Fmsg(#[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>),
    FmsgObjNestStart(bool),
    FmsgPairNestStart(bool),
    FmsgArrNestStart(bool),
    /// Closes whichever nest is open. One token for all three kinds, so a
    /// decoder has to track the nesting itself.
    FmsgNestEnd(bool),
    FmsgObjName(String),
    FmsgObjValueType(VarType),
    /// The value, whose encoding is given by the preceding
    /// [`DevlinkAttr::FmsgObjValueType`].
    FmsgObjValueData(Vec<u8>),

    // --- Regions, line cards, firmware flash ---
    RegionName(String),
    LinecardIndex(u32),
    FlashUpdateFileName(String),
    FlashUpdateComponent(String),
    /// Which sections a flash may overwrite, as a bitfield of
    /// `enum devlink_flash_overwrite` positions.
    FlashUpdateOverwriteMask(Bitfield32),
    /// Free-text progress line, e.g. "Flashing component".
    FlashUpdateStatusMsg(String),
    FlashUpdateStatusDone(u64),
    /// Zero means the driver reports no total, so `Done` is not a fraction.
    FlashUpdateStatusTotal(u64),

    /// Another devlink instance belonging to this one.
    ///
    /// Carries a nested `BUS_NAME`/`DEV_NAME`. On mlx5 this is how a PCI
    /// instance names the *auxiliary* instance that owns its ports -- the
    /// only way to find it without guessing the name.
    NestedDevlink(
        #[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>,
    ),
    /// Device-wide statistics: reload counts, local and remote.
    DevStats(
        #[cfg_attr(feature = "bolero", generator(leaves()))] Vec<DevlinkAttr>,
    ),
    HealthReporterBurstPeriod(u64),

    Other(#[cfg_attr(feature = "bolero", generator(default_nla()))] DefaultNla),
}

/// `DefaultNla` cannot implement `TypeGenerator` in its own crate.
#[cfg(feature = "bolero")]
fn default_nla() -> impl bolero_generator::ValueGenerator<Output = DefaultNla> {
    use bolero_generator::{produce, ValueGenerator};
    (produce::<u16>(), produce::<Vec<u8>>())
        .map_gen(|(kind, value)| DefaultNla::new(kind, value))
}

/// Generate port function children.
#[cfg(feature = "bolero")]
fn port_fn_leaves(
) -> impl bolero_generator::ValueGenerator<Output = Vec<PortFunctionAttr>> {
    use bolero_generator::{produce, ValueGenerator};
    produce::<Vec<(u8, u32)>>().map_gen(|entries| {
        entries
            .into_iter()
            .map(|(selector, value)| match selector % 3 {
                0 => PortFunctionAttr::MaxIoEqs(value),
                1 => {
                    PortFunctionAttr::Caps(crate::Bitfield32::set(value & 0xf))
                }
                _ => PortFunctionAttr::HwAddr(value.to_ne_bytes().to_vec()),
            })
            .collect()
    })
}

/// Generate `DEVLINK_ATTR_STATS` children.
#[cfg(feature = "bolero")]
fn stats_leaves(
) -> impl bolero_generator::ValueGenerator<Output = Vec<StatsAttr>> {
    use bolero_generator::{produce, ValueGenerator};
    produce::<Vec<(u8, u64)>>().map_gen(|entries| {
        entries
            .into_iter()
            .map(|(selector, value)| match selector % 3 {
                0 => StatsAttr::RxPackets(value),
                1 => StatsAttr::RxBytes(value),
                _ => StatsAttr::RxDropped(value),
            })
            .collect()
    })
}

/// Generate `DEVLINK_ATTR_TRAP_METADATA` children.
#[cfg(feature = "bolero")]
fn metadata_leaves(
) -> impl bolero_generator::ValueGenerator<Output = Vec<TrapMetadataAttr>> {
    use bolero_generator::{produce, ValueGenerator};
    produce::<Vec<bool>>().map_gen(|entries| {
        entries
            .into_iter()
            .map(|in_port| {
                if in_port {
                    TrapMetadataAttr::InPort
                } else {
                    TrapMetadataAttr::FaCookie
                }
            })
            .collect()
    })
}

/// Generate the contents of a nested table, leaves only so generation
/// terminates on this recursive type.
#[cfg(feature = "bolero")]
fn leaves() -> impl bolero_generator::ValueGenerator<Output = Vec<DevlinkAttr>>
{
    use bolero_generator::{produce, ValueGenerator};
    produce::<Vec<(u8, u32)>>().map_gen(|entries| {
        entries
            .into_iter()
            .map(|(selector, value)| match selector % 4 {
                0 => DevlinkAttr::PortNumber(value),
                1 => DevlinkAttr::InfoVersionName(format!("v{value}")),
                2 => DevlinkAttr::ParamValueData(value.to_ne_bytes().to_vec()),
                _ => DevlinkAttr::ParamName(format!("p{value}")),
            })
            .collect()
    })
}

/// Every attribute kind with a dedicated variant.
const MODELLED_KINDS: &[u16] = &[
    DEVLINK_ATTR_BUS_NAME,
    DEVLINK_ATTR_DEV_NAME,
    DEVLINK_ATTR_PORT_INDEX,
    DEVLINK_ATTR_PORT_TYPE,
    DEVLINK_ATTR_PORT_DESIRED_TYPE,
    DEVLINK_ATTR_PORT_NETDEV_IFINDEX,
    DEVLINK_ATTR_PORT_NETDEV_NAME,
    DEVLINK_ATTR_PORT_IBDEV_NAME,
    DEVLINK_ATTR_PORT_SPLIT_COUNT,
    DEVLINK_ATTR_PORT_SPLIT_GROUP,
    DEVLINK_ATTR_PORT_FLAVOUR,
    DEVLINK_ATTR_PORT_NUMBER,
    DEVLINK_ATTR_PORT_SPLIT_SUBPORT_NUMBER,
    DEVLINK_ATTR_ESWITCH_MODE,
    DEVLINK_ATTR_ESWITCH_INLINE_MODE,
    DEVLINK_ATTR_ESWITCH_ENCAP_MODE,
    DEVLINK_ATTR_PARAM,
    DEVLINK_ATTR_PARAM_NAME,
    DEVLINK_ATTR_PARAM_GENERIC,
    DEVLINK_ATTR_PARAM_TYPE,
    DEVLINK_ATTR_PARAM_VALUES_LIST,
    DEVLINK_ATTR_PARAM_VALUE,
    DEVLINK_ATTR_PARAM_VALUE_DATA,
    DEVLINK_ATTR_PARAM_VALUE_CMODE,
    DEVLINK_ATTR_INFO_DRIVER_NAME,
    DEVLINK_ATTR_INFO_SERIAL_NUMBER,
    DEVLINK_ATTR_INFO_VERSION_FIXED,
    DEVLINK_ATTR_INFO_VERSION_RUNNING,
    DEVLINK_ATTR_INFO_VERSION_STORED,
    DEVLINK_ATTR_INFO_VERSION_NAME,
    DEVLINK_ATTR_INFO_VERSION_VALUE,
    DEVLINK_ATTR_INFO_BOARD_SERIAL_NUMBER,
    DEVLINK_ATTR_PORT_LANES,
    DEVLINK_ATTR_PORT_SPLITTABLE,
    DEVLINK_ATTR_PORT_EXTERNAL,
    DEVLINK_ATTR_PORT_CONTROLLER_NUMBER,
    DEVLINK_ATTR_PORT_PCI_PF_NUMBER,
    DEVLINK_ATTR_PORT_PCI_VF_NUMBER,
    DEVLINK_ATTR_PORT_PCI_SF_NUMBER,
    DEVLINK_ATTR_PORT_FUNCTION,
    DEVLINK_ATTR_RELOAD_FAILED,
    DEVLINK_ATTR_RELOAD_ACTION,
    DEVLINK_ATTR_RELOAD_ACTIONS_PERFORMED,
    DEVLINK_ATTR_RELOAD_LIMITS,
    DEVLINK_ATTR_RELOAD_STATS,
    DEVLINK_ATTR_RELOAD_STATS_ENTRY,
    DEVLINK_ATTR_NETNS_PID,
    DEVLINK_ATTR_NETNS_FD,
    DEVLINK_ATTR_NETNS_ID,
    DEVLINK_ATTR_RELOAD_STATS_LIMIT,
    DEVLINK_ATTR_RELOAD_STATS_VALUE,
    DEVLINK_ATTR_REMOTE_RELOAD_STATS,
    DEVLINK_ATTR_RELOAD_ACTION_INFO,
    DEVLINK_ATTR_RELOAD_ACTION_STATS,
    DEVLINK_ATTR_HEALTH_REPORTER,
    DEVLINK_ATTR_HEALTH_REPORTER_NAME,
    DEVLINK_ATTR_HEALTH_REPORTER_STATE,
    DEVLINK_ATTR_HEALTH_REPORTER_ERR_COUNT,
    DEVLINK_ATTR_HEALTH_REPORTER_RECOVER_COUNT,
    DEVLINK_ATTR_HEALTH_REPORTER_DUMP_TS,
    DEVLINK_ATTR_HEALTH_REPORTER_DUMP_TS_NS,
    DEVLINK_ATTR_HEALTH_REPORTER_GRACEFUL_PERIOD,
    DEVLINK_ATTR_HEALTH_REPORTER_AUTO_RECOVER,
    DEVLINK_ATTR_HEALTH_REPORTER_AUTO_DUMP,
    DEVLINK_ATTR_RATE_TYPE,
    DEVLINK_ATTR_RATE_TX_SHARE,
    DEVLINK_ATTR_RATE_TX_MAX,
    DEVLINK_ATTR_RATE_NODE_NAME,
    DEVLINK_ATTR_RATE_PARENT_NODE_NAME,
    DEVLINK_ATTR_RATE_TX_PRIORITY,
    DEVLINK_ATTR_RATE_TX_WEIGHT,
    DEVLINK_ATTR_RATE_TC_BWS,
    DEVLINK_ATTR_TRAP_NAME,
    DEVLINK_ATTR_TRAP_ACTION,
    DEVLINK_ATTR_TRAP_TYPE,
    DEVLINK_ATTR_TRAP_GENERIC,
    DEVLINK_ATTR_TRAP_METADATA,
    DEVLINK_ATTR_STATS,
    DEVLINK_ATTR_TRAP_GROUP_NAME,
    DEVLINK_ATTR_TRAP_POLICER_ID,
    DEVLINK_ATTR_TRAP_POLICER_RATE,
    DEVLINK_ATTR_TRAP_POLICER_BURST,
    DEVLINK_ATTR_REGION_NAME,
    DEVLINK_ATTR_LINECARD_INDEX,
    DEVLINK_ATTR_FLASH_UPDATE_FILE_NAME,
    DEVLINK_ATTR_FLASH_UPDATE_COMPONENT,
    DEVLINK_ATTR_FLASH_UPDATE_STATUS_MSG,
    DEVLINK_ATTR_FLASH_UPDATE_STATUS_DONE,
    DEVLINK_ATTR_FLASH_UPDATE_STATUS_TOTAL,
    DEVLINK_ATTR_FLASH_UPDATE_OVERWRITE_MASK,
    DEVLINK_ATTR_FMSG,
    DEVLINK_ATTR_FMSG_OBJ_NEST_START,
    DEVLINK_ATTR_FMSG_PAIR_NEST_START,
    DEVLINK_ATTR_FMSG_ARR_NEST_START,
    DEVLINK_ATTR_FMSG_NEST_END,
    DEVLINK_ATTR_FMSG_OBJ_NAME,
    DEVLINK_ATTR_FMSG_OBJ_VALUE_TYPE,
    DEVLINK_ATTR_FMSG_OBJ_VALUE_DATA,
    DEVLINK_ATTR_NESTED_DEVLINK,
    DEVLINK_ATTR_DEV_STATS,
    DEVLINK_ATTR_HEALTH_REPORTER_BURST_PERIOD,
];

impl Nla for DevlinkAttr {
    fn value_len(&self) -> usize {
        use DevlinkAttr::*;
        match self {
            // A flag attribute carries no payload; its presence is the value.
            ParamGeneric(_) | TrapGeneric(_) | FmsgObjNestStart(_)
            | FmsgPairNestStart(_) | FmsgArrNestStart(_) | FmsgNestEnd(_) => 0,
            TrapAction(_) | TrapType(_) | FmsgObjValueType(_) => 1,
            EswitchInlineMode(_)
            | EswitchEncapMode(_)
            | ParamType(_)
            | ParamValueCmode(_)
            | PortSplittable(_)
            | PortExternal(_)
            | ReloadFailed(_)
            | ReloadAction(_)
            | ReloadStatsLimit(_)
            | HealthReporterState(_)
            | HealthReporterAutoRecover(_)
            | HealthReporterAutoDump(_) => 1,
            ReloadActionsPerformed(_)
            | ReloadLimits(_)
            | FlashUpdateOverwriteMask(_) => Bitfield32::LEN,
            HealthReporterErrCount(_)
            | HealthReporterRecoverCount(_)
            | HealthReporterDumpTs(_)
            | HealthReporterDumpTsNs(_)
            | HealthReporterGracefulPeriod(_)
            | RateTxShare(_)
            | RateTxMax(_)
            | TrapPolicerRate(_)
            | TrapPolicerBurst(_)
            | FlashUpdateStatusDone(_)
            | FlashUpdateStatusTotal(_)
            | HealthReporterBurstPeriod(_) => 8,
            PortType(_) | PortDesiredType(_) | PortFlavour(_)
            | EswitchMode(_) | PortPciPfNumber(_) | PortPciVfNumber(_)
            | RateType(_) => 2,
            PortIndex(_)
            | PortNetdevIfindex(_)
            | PortSplitCount(_)
            | PortSplitGroup(_)
            | PortNumber(_)
            | PortSplitSubportNumber(_)
            | PortLanes(_)
            | PortControllerNumber(_)
            | PortPciSfNumber(_)
            | ReloadStatsValue(_)
            | NetnsPid(_)
            | NetnsFd(_)
            | NetnsId(_)
            | RateTxPriority(_)
            | RateTxWeight(_)
            | TrapPolicerId(_)
            | LinecardIndex(_) => 4,
            BusName(s)
            | DevName(s)
            | PortNetdevName(s)
            | PortIbdevName(s)
            | ParamName(s)
            | InfoDriverName(s)
            | InfoSerialNumber(s)
            | InfoVersionName(s)
            | InfoVersionValue(s)
            | InfoBoardSerialNumber(s)
            | HealthReporterName(s)
            | RateNodeName(s)
            | RateParentNodeName(s)
            | TrapName(s)
            | TrapGroupName(s)
            | RegionName(s)
            | FlashUpdateFileName(s)
            | FlashUpdateComponent(s)
            | FlashUpdateStatusMsg(s)
            | FmsgObjName(s) => s.len() + 1,
            ParamValueData(v) | FmsgObjValueData(v) => v.len(),
            Param(nested)
            | ParamValuesList(nested)
            | ParamValue(nested)
            | InfoVersionFixed(nested)
            | InfoVersionRunning(nested)
            | InfoVersionStored(nested)
            | ReloadStats(nested)
            | ReloadStatsEntry(nested)
            | RemoteReloadStats(nested)
            | ReloadActionInfo(nested)
            | ReloadActionStats(nested)
            | HealthReporter(nested)
            | RateTcBws(nested) => nested.as_slice().buffer_len(),
            Fmsg(nested) | NestedDevlink(nested) | DevStats(nested) => {
                nested.as_slice().buffer_len()
            }
            PortFunction(nested) => nested.as_slice().buffer_len(),
            Stats(nested) => nested.as_slice().buffer_len(),
            TrapMetadata(nested) => nested.as_slice().buffer_len(),
            Other(nla) => nla.value_len(),
        }
    }

    fn kind(&self) -> u16 {
        use DevlinkAttr::*;
        match self {
            BusName(_) => DEVLINK_ATTR_BUS_NAME,
            DevName(_) => DEVLINK_ATTR_DEV_NAME,
            PortIndex(_) => DEVLINK_ATTR_PORT_INDEX,
            PortType(_) => DEVLINK_ATTR_PORT_TYPE,
            PortDesiredType(_) => DEVLINK_ATTR_PORT_DESIRED_TYPE,
            PortNetdevIfindex(_) => DEVLINK_ATTR_PORT_NETDEV_IFINDEX,
            PortNetdevName(_) => DEVLINK_ATTR_PORT_NETDEV_NAME,
            PortIbdevName(_) => DEVLINK_ATTR_PORT_IBDEV_NAME,
            PortSplitCount(_) => DEVLINK_ATTR_PORT_SPLIT_COUNT,
            PortSplitGroup(_) => DEVLINK_ATTR_PORT_SPLIT_GROUP,
            PortFlavour(_) => DEVLINK_ATTR_PORT_FLAVOUR,
            PortNumber(_) => DEVLINK_ATTR_PORT_NUMBER,
            PortSplitSubportNumber(_) => DEVLINK_ATTR_PORT_SPLIT_SUBPORT_NUMBER,
            EswitchMode(_) => DEVLINK_ATTR_ESWITCH_MODE,
            EswitchInlineMode(_) => DEVLINK_ATTR_ESWITCH_INLINE_MODE,
            EswitchEncapMode(_) => DEVLINK_ATTR_ESWITCH_ENCAP_MODE,
            Param(_) => DEVLINK_ATTR_PARAM,
            ParamName(_) => DEVLINK_ATTR_PARAM_NAME,
            ParamGeneric(_) => DEVLINK_ATTR_PARAM_GENERIC,
            ParamType(_) => DEVLINK_ATTR_PARAM_TYPE,
            ParamValuesList(_) => DEVLINK_ATTR_PARAM_VALUES_LIST,
            ParamValue(_) => DEVLINK_ATTR_PARAM_VALUE,
            ParamValueData(_) => DEVLINK_ATTR_PARAM_VALUE_DATA,
            ParamValueCmode(_) => DEVLINK_ATTR_PARAM_VALUE_CMODE,
            InfoDriverName(_) => DEVLINK_ATTR_INFO_DRIVER_NAME,
            InfoSerialNumber(_) => DEVLINK_ATTR_INFO_SERIAL_NUMBER,
            InfoVersionFixed(_) => DEVLINK_ATTR_INFO_VERSION_FIXED,
            InfoVersionRunning(_) => DEVLINK_ATTR_INFO_VERSION_RUNNING,
            InfoVersionStored(_) => DEVLINK_ATTR_INFO_VERSION_STORED,
            InfoVersionName(_) => DEVLINK_ATTR_INFO_VERSION_NAME,
            InfoVersionValue(_) => DEVLINK_ATTR_INFO_VERSION_VALUE,
            InfoBoardSerialNumber(_) => DEVLINK_ATTR_INFO_BOARD_SERIAL_NUMBER,
            PortLanes(_) => DEVLINK_ATTR_PORT_LANES,
            PortSplittable(_) => DEVLINK_ATTR_PORT_SPLITTABLE,
            PortExternal(_) => DEVLINK_ATTR_PORT_EXTERNAL,
            PortControllerNumber(_) => DEVLINK_ATTR_PORT_CONTROLLER_NUMBER,
            PortPciPfNumber(_) => DEVLINK_ATTR_PORT_PCI_PF_NUMBER,
            PortPciVfNumber(_) => DEVLINK_ATTR_PORT_PCI_VF_NUMBER,
            PortPciSfNumber(_) => DEVLINK_ATTR_PORT_PCI_SF_NUMBER,
            // The kernel parses this with `nla_parse_nested`, and devlink(8)
            // sets NLA_F_NESTED on it. Without the flag the request is
            // rejected with EINVAL. `NlaBuffer::kind` masks the flag off
            // again on the way in, so this still round-trips.
            PortFunction(_) => DEVLINK_ATTR_PORT_FUNCTION | NLA_F_NESTED,
            ReloadFailed(_) => DEVLINK_ATTR_RELOAD_FAILED,
            ReloadAction(_) => DEVLINK_ATTR_RELOAD_ACTION,
            ReloadActionsPerformed(_) => DEVLINK_ATTR_RELOAD_ACTIONS_PERFORMED,
            ReloadLimits(_) => DEVLINK_ATTR_RELOAD_LIMITS,
            ReloadStats(_) => DEVLINK_ATTR_RELOAD_STATS,
            ReloadStatsEntry(_) => DEVLINK_ATTR_RELOAD_STATS_ENTRY,
            NetnsPid(_) => DEVLINK_ATTR_NETNS_PID,
            NetnsFd(_) => DEVLINK_ATTR_NETNS_FD,
            NetnsId(_) => DEVLINK_ATTR_NETNS_ID,
            ReloadStatsLimit(_) => DEVLINK_ATTR_RELOAD_STATS_LIMIT,
            ReloadStatsValue(_) => DEVLINK_ATTR_RELOAD_STATS_VALUE,
            RemoteReloadStats(_) => DEVLINK_ATTR_REMOTE_RELOAD_STATS,
            ReloadActionInfo(_) => DEVLINK_ATTR_RELOAD_ACTION_INFO,
            ReloadActionStats(_) => DEVLINK_ATTR_RELOAD_ACTION_STATS,
            HealthReporter(_) => DEVLINK_ATTR_HEALTH_REPORTER,
            HealthReporterName(_) => DEVLINK_ATTR_HEALTH_REPORTER_NAME,
            HealthReporterState(_) => DEVLINK_ATTR_HEALTH_REPORTER_STATE,
            HealthReporterErrCount(_) => DEVLINK_ATTR_HEALTH_REPORTER_ERR_COUNT,
            HealthReporterRecoverCount(_) => {
                DEVLINK_ATTR_HEALTH_REPORTER_RECOVER_COUNT
            }
            HealthReporterDumpTs(_) => DEVLINK_ATTR_HEALTH_REPORTER_DUMP_TS,
            HealthReporterDumpTsNs(_) => {
                DEVLINK_ATTR_HEALTH_REPORTER_DUMP_TS_NS
            }
            HealthReporterGracefulPeriod(_) => {
                DEVLINK_ATTR_HEALTH_REPORTER_GRACEFUL_PERIOD
            }
            HealthReporterAutoRecover(_) => {
                DEVLINK_ATTR_HEALTH_REPORTER_AUTO_RECOVER
            }
            HealthReporterAutoDump(_) => DEVLINK_ATTR_HEALTH_REPORTER_AUTO_DUMP,
            RateType(_) => DEVLINK_ATTR_RATE_TYPE,
            RateTxShare(_) => DEVLINK_ATTR_RATE_TX_SHARE,
            RateTxMax(_) => DEVLINK_ATTR_RATE_TX_MAX,
            RateNodeName(_) => DEVLINK_ATTR_RATE_NODE_NAME,
            RateParentNodeName(_) => DEVLINK_ATTR_RATE_PARENT_NODE_NAME,
            RateTxPriority(_) => DEVLINK_ATTR_RATE_TX_PRIORITY,
            RateTxWeight(_) => DEVLINK_ATTR_RATE_TX_WEIGHT,
            RateTcBws(_) => DEVLINK_ATTR_RATE_TC_BWS,
            TrapName(_) => DEVLINK_ATTR_TRAP_NAME,
            TrapAction(_) => DEVLINK_ATTR_TRAP_ACTION,
            TrapType(_) => DEVLINK_ATTR_TRAP_TYPE,
            TrapGeneric(_) => DEVLINK_ATTR_TRAP_GENERIC,
            // Receive-only nests. The kernel sets NLA_F_NESTED when it sends
            // these, but unlike PortFunction there is no request that carries
            // them, so there is nothing to reject a bare kind -- emitted
            // without the flag, matching every other nest here.
            TrapMetadata(_) => DEVLINK_ATTR_TRAP_METADATA,
            Stats(_) => DEVLINK_ATTR_STATS,
            TrapGroupName(_) => DEVLINK_ATTR_TRAP_GROUP_NAME,
            TrapPolicerId(_) => DEVLINK_ATTR_TRAP_POLICER_ID,
            TrapPolicerRate(_) => DEVLINK_ATTR_TRAP_POLICER_RATE,
            TrapPolicerBurst(_) => DEVLINK_ATTR_TRAP_POLICER_BURST,
            Fmsg(_) => DEVLINK_ATTR_FMSG,
            FmsgObjNestStart(_) => DEVLINK_ATTR_FMSG_OBJ_NEST_START,
            FmsgPairNestStart(_) => DEVLINK_ATTR_FMSG_PAIR_NEST_START,
            FmsgArrNestStart(_) => DEVLINK_ATTR_FMSG_ARR_NEST_START,
            FmsgNestEnd(_) => DEVLINK_ATTR_FMSG_NEST_END,
            FmsgObjName(_) => DEVLINK_ATTR_FMSG_OBJ_NAME,
            FmsgObjValueType(_) => DEVLINK_ATTR_FMSG_OBJ_VALUE_TYPE,
            FmsgObjValueData(_) => DEVLINK_ATTR_FMSG_OBJ_VALUE_DATA,
            NestedDevlink(_) => DEVLINK_ATTR_NESTED_DEVLINK,
            DevStats(_) => DEVLINK_ATTR_DEV_STATS,
            HealthReporterBurstPeriod(_) => {
                DEVLINK_ATTR_HEALTH_REPORTER_BURST_PERIOD
            }
            RegionName(_) => DEVLINK_ATTR_REGION_NAME,
            LinecardIndex(_) => DEVLINK_ATTR_LINECARD_INDEX,
            FlashUpdateFileName(_) => DEVLINK_ATTR_FLASH_UPDATE_FILE_NAME,
            FlashUpdateComponent(_) => DEVLINK_ATTR_FLASH_UPDATE_COMPONENT,
            FlashUpdateOverwriteMask(_) => {
                DEVLINK_ATTR_FLASH_UPDATE_OVERWRITE_MASK
            }
            FlashUpdateStatusMsg(_) => DEVLINK_ATTR_FLASH_UPDATE_STATUS_MSG,
            FlashUpdateStatusDone(_) => DEVLINK_ATTR_FLASH_UPDATE_STATUS_DONE,
            FlashUpdateStatusTotal(_) => DEVLINK_ATTR_FLASH_UPDATE_STATUS_TOTAL,
            Other(nla) => nla.kind(),
        }
    }

    fn emit_value(&self, buffer: &mut [u8]) {
        use DevlinkAttr::*;
        match self {
            ParamGeneric(_) | TrapGeneric(_) | FmsgObjNestStart(_)
            | FmsgPairNestStart(_) | FmsgArrNestStart(_) | FmsgNestEnd(_) => {}
            TrapAction(v) => buffer[0] = u8::from(*v),
            TrapType(v) => buffer[0] = u8::from(*v),
            FmsgObjValueType(v) => buffer[0] = u8::from(*v),
            EswitchInlineMode(v)
            | EswitchEncapMode(v)
            | PortSplittable(v)
            | PortExternal(v)
            | ReloadFailed(v)
            | ReloadStatsLimit(v)
            | HealthReporterAutoRecover(v)
            | HealthReporterAutoDump(v) => buffer[0] = *v,
            ReloadAction(v) => buffer[0] = u8::from(*v),
            HealthReporterState(v) => buffer[0] = u8::from(*v),
            ReloadActionsPerformed(v)
            | ReloadLimits(v)
            | FlashUpdateOverwriteMask(v) => v.emit(buffer),
            HealthReporterErrCount(v)
            | HealthReporterRecoverCount(v)
            | HealthReporterDumpTs(v)
            | HealthReporterDumpTsNs(v)
            | HealthReporterGracefulPeriod(v)
            | RateTxShare(v)
            | RateTxMax(v)
            | TrapPolicerRate(v)
            | TrapPolicerBurst(v)
            | FlashUpdateStatusDone(v)
            | FlashUpdateStatusTotal(v)
            | HealthReporterBurstPeriod(v) => {
                buffer[..8].copy_from_slice(&v.to_ne_bytes())
            }
            ParamType(v) => buffer[0] = u8::from(*v),
            ParamValueCmode(v) => buffer[0] = u8::from(*v),
            PortType(v) | PortDesiredType(v) | PortFlavour(v)
            | PortPciPfNumber(v) | PortPciVfNumber(v) => {
                buffer[..2].copy_from_slice(&v.to_ne_bytes())
            }
            RateType(v) => {
                buffer[..2].copy_from_slice(&u16::from(*v).to_ne_bytes())
            }
            EswitchMode(v) => {
                buffer[..2].copy_from_slice(&u16::from(*v).to_ne_bytes())
            }
            PortIndex(v)
            | PortNetdevIfindex(v)
            | PortSplitCount(v)
            | PortSplitGroup(v)
            | PortNumber(v)
            | PortSplitSubportNumber(v)
            | PortLanes(v)
            | PortControllerNumber(v)
            | PortPciSfNumber(v)
            | ReloadStatsValue(v)
            | NetnsPid(v)
            | NetnsFd(v)
            | NetnsId(v)
            | RateTxPriority(v)
            | RateTxWeight(v)
            | TrapPolicerId(v)
            | LinecardIndex(v) => buffer[..4].copy_from_slice(&v.to_ne_bytes()),
            BusName(s)
            | DevName(s)
            | PortNetdevName(s)
            | PortIbdevName(s)
            | ParamName(s)
            | InfoDriverName(s)
            | InfoSerialNumber(s)
            | InfoVersionName(s)
            | InfoVersionValue(s)
            | InfoBoardSerialNumber(s)
            | HealthReporterName(s)
            | RateNodeName(s)
            | RateParentNodeName(s)
            | TrapName(s)
            | TrapGroupName(s)
            | RegionName(s)
            | FlashUpdateFileName(s)
            | FlashUpdateComponent(s)
            | FlashUpdateStatusMsg(s)
            | FmsgObjName(s) => {
                buffer[..s.len()].copy_from_slice(s.as_bytes());
                buffer[s.len()] = 0;
            }
            ParamValueData(v) | FmsgObjValueData(v) => {
                buffer[..v.len()].copy_from_slice(v)
            }
            Param(nested)
            | ParamValuesList(nested)
            | ParamValue(nested)
            | InfoVersionFixed(nested)
            | InfoVersionRunning(nested)
            | InfoVersionStored(nested)
            | ReloadStats(nested)
            | ReloadStatsEntry(nested)
            | RemoteReloadStats(nested)
            | ReloadActionInfo(nested)
            | ReloadActionStats(nested)
            | HealthReporter(nested)
            | RateTcBws(nested) => nested.as_slice().emit(buffer),
            Fmsg(nested) | NestedDevlink(nested) | DevStats(nested) => {
                nested.as_slice().emit(buffer)
            }
            PortFunction(nested) => nested.as_slice().emit(buffer),
            Stats(nested) => nested.as_slice().emit(buffer),
            TrapMetadata(nested) => nested.as_slice().emit(buffer),
            Other(nla) => nla.emit_value(buffer),
        }
    }
}

fn parse_nested(
    payload: &[u8],
    depth: usize,
) -> Result<Vec<DevlinkAttr>, DecodeError> {
    let mut nested = Vec::new();
    for nla in NlasIterator::new(payload) {
        nested.push(DevlinkAttr::parse_with_depth(&nla?, depth)?);
    }
    Ok(nested)
}

impl DevlinkAttr {
    fn parse_with_depth<T: AsRef<[u8]> + ?Sized>(
        buf: &NlaBuffer<&T>,
        depth: usize,
    ) -> Result<Self, DecodeError> {
        let payload = buf.value();

        let nested = |depth: usize| -> Result<Option<Vec<Self>>, DecodeError> {
            if depth >= MAX_NESTING_DEPTH {
                Ok(None)
            } else {
                parse_nested(payload, depth + 1).map(Some)
            }
        };

        macro_rules! nest {
            ($variant:path) => {
                match nested(depth)? {
                    Some(children) => $variant(children),
                    None => Self::Other(DefaultNla::parse(buf)?),
                }
            };
        }

        Ok(match buf.kind() {
            DEVLINK_ATTR_BUS_NAME => Self::BusName(parse_string(payload)?),
            DEVLINK_ATTR_DEV_NAME => Self::DevName(parse_string(payload)?),
            DEVLINK_ATTR_PORT_INDEX => Self::PortIndex(parse_u32(payload)?),
            DEVLINK_ATTR_PORT_TYPE => Self::PortType(parse_u16(payload)?),
            DEVLINK_ATTR_PORT_DESIRED_TYPE => {
                Self::PortDesiredType(parse_u16(payload)?)
            }
            DEVLINK_ATTR_PORT_NETDEV_IFINDEX => {
                Self::PortNetdevIfindex(parse_u32(payload)?)
            }
            DEVLINK_ATTR_PORT_NETDEV_NAME => {
                Self::PortNetdevName(parse_string(payload)?)
            }
            DEVLINK_ATTR_PORT_IBDEV_NAME => {
                Self::PortIbdevName(parse_string(payload)?)
            }
            DEVLINK_ATTR_PORT_SPLIT_COUNT => {
                Self::PortSplitCount(parse_u32(payload)?)
            }
            DEVLINK_ATTR_PORT_SPLIT_GROUP => {
                Self::PortSplitGroup(parse_u32(payload)?)
            }
            DEVLINK_ATTR_PORT_FLAVOUR => Self::PortFlavour(parse_u16(payload)?),
            DEVLINK_ATTR_PORT_NUMBER => Self::PortNumber(parse_u32(payload)?),
            DEVLINK_ATTR_PORT_SPLIT_SUBPORT_NUMBER => {
                Self::PortSplitSubportNumber(parse_u32(payload)?)
            }
            DEVLINK_ATTR_ESWITCH_MODE => {
                Self::EswitchMode(parse_u16(payload)?.into())
            }
            DEVLINK_ATTR_ESWITCH_INLINE_MODE => {
                Self::EswitchInlineMode(parse_u8(payload)?)
            }
            DEVLINK_ATTR_ESWITCH_ENCAP_MODE => {
                Self::EswitchEncapMode(parse_u8(payload)?)
            }
            DEVLINK_ATTR_PARAM => nest!(Self::Param),
            DEVLINK_ATTR_PARAM_NAME => Self::ParamName(parse_string(payload)?),
            // A flag's presence is its value.
            DEVLINK_ATTR_PARAM_GENERIC => Self::ParamGeneric(true),
            DEVLINK_ATTR_PARAM_TYPE => {
                Self::ParamType(parse_u8(payload)?.into())
            }
            DEVLINK_ATTR_PARAM_VALUES_LIST => nest!(Self::ParamValuesList),
            DEVLINK_ATTR_PARAM_VALUE => nest!(Self::ParamValue),
            DEVLINK_ATTR_PARAM_VALUE_DATA => {
                Self::ParamValueData(payload.to_vec())
            }
            DEVLINK_ATTR_PARAM_VALUE_CMODE => {
                Self::ParamValueCmode(parse_u8(payload)?.into())
            }
            DEVLINK_ATTR_INFO_DRIVER_NAME => {
                Self::InfoDriverName(parse_string(payload)?)
            }
            DEVLINK_ATTR_INFO_SERIAL_NUMBER => {
                Self::InfoSerialNumber(parse_string(payload)?)
            }
            DEVLINK_ATTR_INFO_VERSION_FIXED => nest!(Self::InfoVersionFixed),
            DEVLINK_ATTR_INFO_VERSION_RUNNING => {
                nest!(Self::InfoVersionRunning)
            }
            DEVLINK_ATTR_INFO_VERSION_STORED => nest!(Self::InfoVersionStored),
            DEVLINK_ATTR_INFO_VERSION_NAME => {
                Self::InfoVersionName(parse_string(payload)?)
            }
            DEVLINK_ATTR_INFO_VERSION_VALUE => {
                Self::InfoVersionValue(parse_string(payload)?)
            }
            DEVLINK_ATTR_INFO_BOARD_SERIAL_NUMBER => {
                Self::InfoBoardSerialNumber(parse_string(payload)?)
            }
            DEVLINK_ATTR_PORT_LANES => Self::PortLanes(parse_u32(payload)?),
            DEVLINK_ATTR_PORT_SPLITTABLE => {
                Self::PortSplittable(parse_u8(payload)?)
            }
            DEVLINK_ATTR_PORT_EXTERNAL => {
                Self::PortExternal(parse_u8(payload)?)
            }
            DEVLINK_ATTR_PORT_CONTROLLER_NUMBER => {
                Self::PortControllerNumber(parse_u32(payload)?)
            }
            DEVLINK_ATTR_PORT_PCI_PF_NUMBER => {
                Self::PortPciPfNumber(parse_u16(payload)?)
            }
            DEVLINK_ATTR_PORT_PCI_VF_NUMBER => {
                Self::PortPciVfNumber(parse_u16(payload)?)
            }
            DEVLINK_ATTR_PORT_PCI_SF_NUMBER => {
                Self::PortPciSfNumber(parse_u32(payload)?)
            }
            // Parsed with its own namespace, not this one.
            DEVLINK_ATTR_PORT_FUNCTION => {
                let mut children = Vec::new();
                for nla in NlasIterator::new(payload) {
                    children.push(PortFunctionAttr::parse(&nla?)?);
                }
                Self::PortFunction(children)
            }
            DEVLINK_ATTR_RELOAD_FAILED => {
                Self::ReloadFailed(parse_u8(payload)?)
            }
            DEVLINK_ATTR_RELOAD_ACTION => {
                Self::ReloadAction(parse_u8(payload)?.into())
            }
            DEVLINK_ATTR_RELOAD_ACTIONS_PERFORMED => {
                Self::ReloadActionsPerformed(Bitfield32::parse(payload)?)
            }
            DEVLINK_ATTR_RELOAD_LIMITS => {
                Self::ReloadLimits(Bitfield32::parse(payload)?)
            }
            DEVLINK_ATTR_RELOAD_STATS => nest!(Self::ReloadStats),
            DEVLINK_ATTR_RELOAD_STATS_ENTRY => nest!(Self::ReloadStatsEntry),
            DEVLINK_ATTR_NETNS_PID => Self::NetnsPid(parse_u32(payload)?),
            DEVLINK_ATTR_NETNS_FD => Self::NetnsFd(parse_u32(payload)?),
            DEVLINK_ATTR_NETNS_ID => Self::NetnsId(parse_u32(payload)?),
            DEVLINK_ATTR_RELOAD_STATS_LIMIT => {
                Self::ReloadStatsLimit(parse_u8(payload)?)
            }
            DEVLINK_ATTR_RELOAD_STATS_VALUE => {
                Self::ReloadStatsValue(parse_u32(payload)?)
            }
            DEVLINK_ATTR_REMOTE_RELOAD_STATS => {
                nest!(Self::RemoteReloadStats)
            }
            DEVLINK_ATTR_RELOAD_ACTION_INFO => nest!(Self::ReloadActionInfo),
            DEVLINK_ATTR_RELOAD_ACTION_STATS => nest!(Self::ReloadActionStats),
            DEVLINK_ATTR_HEALTH_REPORTER => nest!(Self::HealthReporter),
            DEVLINK_ATTR_HEALTH_REPORTER_NAME => {
                Self::HealthReporterName(parse_string(payload)?)
            }
            DEVLINK_ATTR_HEALTH_REPORTER_STATE => {
                Self::HealthReporterState(parse_u8(payload)?.into())
            }
            DEVLINK_ATTR_HEALTH_REPORTER_ERR_COUNT => {
                Self::HealthReporterErrCount(parse_u64(payload)?)
            }
            DEVLINK_ATTR_HEALTH_REPORTER_RECOVER_COUNT => {
                Self::HealthReporterRecoverCount(parse_u64(payload)?)
            }
            DEVLINK_ATTR_HEALTH_REPORTER_DUMP_TS => {
                Self::HealthReporterDumpTs(parse_u64(payload)?)
            }
            DEVLINK_ATTR_HEALTH_REPORTER_DUMP_TS_NS => {
                Self::HealthReporterDumpTsNs(parse_u64(payload)?)
            }
            DEVLINK_ATTR_HEALTH_REPORTER_GRACEFUL_PERIOD => {
                Self::HealthReporterGracefulPeriod(parse_u64(payload)?)
            }
            DEVLINK_ATTR_HEALTH_REPORTER_AUTO_RECOVER => {
                Self::HealthReporterAutoRecover(parse_u8(payload)?)
            }
            DEVLINK_ATTR_HEALTH_REPORTER_AUTO_DUMP => {
                Self::HealthReporterAutoDump(parse_u8(payload)?)
            }
            DEVLINK_ATTR_RATE_TYPE => {
                Self::RateType(parse_u16(payload)?.into())
            }
            DEVLINK_ATTR_RATE_TX_SHARE => {
                Self::RateTxShare(parse_u64(payload)?)
            }
            DEVLINK_ATTR_RATE_TX_MAX => Self::RateTxMax(parse_u64(payload)?),
            DEVLINK_ATTR_RATE_NODE_NAME => {
                Self::RateNodeName(parse_string(payload)?)
            }
            DEVLINK_ATTR_RATE_PARENT_NODE_NAME => {
                Self::RateParentNodeName(parse_string(payload)?)
            }
            DEVLINK_ATTR_RATE_TX_PRIORITY => {
                Self::RateTxPriority(parse_u32(payload)?)
            }
            DEVLINK_ATTR_RATE_TX_WEIGHT => {
                Self::RateTxWeight(parse_u32(payload)?)
            }
            DEVLINK_ATTR_RATE_TC_BWS => nest!(Self::RateTcBws),
            DEVLINK_ATTR_TRAP_NAME => Self::TrapName(parse_string(payload)?),
            DEVLINK_ATTR_TRAP_ACTION => {
                Self::TrapAction(parse_u8(payload)?.into())
            }
            DEVLINK_ATTR_TRAP_TYPE => Self::TrapType(parse_u8(payload)?.into()),
            // A flag's presence is its value.
            DEVLINK_ATTR_TRAP_GENERIC => Self::TrapGeneric(true),
            // Parsed with their own namespaces, not this one.
            DEVLINK_ATTR_TRAP_METADATA => {
                let mut children = Vec::new();
                for nla in NlasIterator::new(payload) {
                    children.push(TrapMetadataAttr::parse(&nla?)?);
                }
                Self::TrapMetadata(children)
            }
            DEVLINK_ATTR_STATS => {
                let mut children = Vec::new();
                for nla in NlasIterator::new(payload) {
                    children.push(StatsAttr::parse(&nla?)?);
                }
                Self::Stats(children)
            }
            DEVLINK_ATTR_TRAP_GROUP_NAME => {
                Self::TrapGroupName(parse_string(payload)?)
            }
            DEVLINK_ATTR_TRAP_POLICER_ID => {
                Self::TrapPolicerId(parse_u32(payload)?)
            }
            DEVLINK_ATTR_TRAP_POLICER_RATE => {
                Self::TrapPolicerRate(parse_u64(payload)?)
            }
            DEVLINK_ATTR_TRAP_POLICER_BURST => {
                Self::TrapPolicerBurst(parse_u64(payload)?)
            }
            DEVLINK_ATTR_FMSG => nest!(Self::Fmsg),
            // Flags: presence is the value.
            DEVLINK_ATTR_FMSG_OBJ_NEST_START => Self::FmsgObjNestStart(true),
            DEVLINK_ATTR_FMSG_PAIR_NEST_START => Self::FmsgPairNestStart(true),
            DEVLINK_ATTR_FMSG_ARR_NEST_START => Self::FmsgArrNestStart(true),
            DEVLINK_ATTR_FMSG_NEST_END => Self::FmsgNestEnd(true),
            DEVLINK_ATTR_FMSG_OBJ_NAME => {
                Self::FmsgObjName(parse_string(payload)?)
            }
            DEVLINK_ATTR_FMSG_OBJ_VALUE_TYPE => {
                Self::FmsgObjValueType(parse_u8(payload)?.into())
            }
            DEVLINK_ATTR_FMSG_OBJ_VALUE_DATA => {
                Self::FmsgObjValueData(payload.to_vec())
            }
            DEVLINK_ATTR_NESTED_DEVLINK => nest!(Self::NestedDevlink),
            DEVLINK_ATTR_DEV_STATS => nest!(Self::DevStats),
            DEVLINK_ATTR_HEALTH_REPORTER_BURST_PERIOD => {
                Self::HealthReporterBurstPeriod(parse_u64(payload)?)
            }
            DEVLINK_ATTR_REGION_NAME => {
                Self::RegionName(parse_string(payload)?)
            }
            DEVLINK_ATTR_LINECARD_INDEX => {
                Self::LinecardIndex(parse_u32(payload)?)
            }
            DEVLINK_ATTR_FLASH_UPDATE_FILE_NAME => {
                Self::FlashUpdateFileName(parse_string(payload)?)
            }
            DEVLINK_ATTR_FLASH_UPDATE_COMPONENT => {
                Self::FlashUpdateComponent(parse_string(payload)?)
            }
            DEVLINK_ATTR_FLASH_UPDATE_OVERWRITE_MASK => {
                Self::FlashUpdateOverwriteMask(Bitfield32::parse(payload)?)
            }
            DEVLINK_ATTR_FLASH_UPDATE_STATUS_MSG => {
                Self::FlashUpdateStatusMsg(parse_string(payload)?)
            }
            DEVLINK_ATTR_FLASH_UPDATE_STATUS_DONE => {
                Self::FlashUpdateStatusDone(parse_u64(payload)?)
            }
            DEVLINK_ATTR_FLASH_UPDATE_STATUS_TOTAL => {
                Self::FlashUpdateStatusTotal(parse_u64(payload)?)
            }
            _ => Self::Other(DefaultNla::parse(buf)?),
        })
    }

    /// Whether this value is the canonical representation of its bytes.
    ///
    /// See the equivalent in `netlink-packet-rdma`: `Other` holding a modelled
    /// kind, flag bits outside [`NLA_TYPE_MASK`], strings with interior NULs,
    /// and sub-enum `Other`s that name a modelled value are all non-canonical.
    ///
    /// [`DevlinkAttr::ParamGeneric`] holding `false` is also non-canonical: a
    /// flag attribute is either present or absent, so `false` cannot be
    /// encoded.
    pub fn is_canonical(&self) -> bool {
        match self {
            Self::Other(nla) => {
                nla.kind() & !NLA_TYPE_MASK == 0
                    && !Self::models_kind(nla.kind())
            }
            Self::ParamGeneric(present)
            | Self::TrapGeneric(present)
            | Self::FmsgObjNestStart(present)
            | Self::FmsgPairNestStart(present)
            | Self::FmsgArrNestStart(present)
            | Self::FmsgNestEnd(present) => *present,
            Self::BusName(s)
            | Self::DevName(s)
            | Self::PortNetdevName(s)
            | Self::PortIbdevName(s)
            | Self::ParamName(s)
            | Self::InfoDriverName(s)
            | Self::InfoSerialNumber(s)
            | Self::InfoVersionName(s)
            | Self::InfoVersionValue(s)
            | Self::InfoBoardSerialNumber(s)
            | Self::HealthReporterName(s)
            | Self::RateNodeName(s)
            | Self::RateParentNodeName(s)
            | Self::TrapName(s)
            | Self::TrapGroupName(s)
            | Self::RegionName(s)
            | Self::FlashUpdateFileName(s)
            | Self::FlashUpdateComponent(s)
            | Self::FlashUpdateStatusMsg(s)
            | Self::FmsgObjName(s) => !s.as_bytes().contains(&0),
            Self::EswitchMode(v) => EswitchMode::from(u16::from(*v)) == *v,
            Self::ParamType(v) => ParamType::from(u8::from(*v)) == *v,
            Self::ParamValueCmode(v) => ParamCmode::from(u8::from(*v)) == *v,
            Self::ReloadAction(v) => ReloadAction::from(u8::from(*v)) == *v,
            Self::HealthReporterState(v) => {
                HealthState::from(u8::from(*v)) == *v
            }
            Self::RateType(v) => RateType::from(u16::from(*v)) == *v,
            Self::TrapAction(v) => TrapAction::from(u8::from(*v)) == *v,
            Self::TrapType(v) => TrapType::from(u8::from(*v)) == *v,
            Self::FmsgObjValueType(v) => VarType::from(u8::from(*v)) == *v,
            Self::Param(nested)
            | Self::ParamValuesList(nested)
            | Self::ParamValue(nested)
            | Self::InfoVersionFixed(nested)
            | Self::InfoVersionRunning(nested)
            | Self::InfoVersionStored(nested)
            | Self::ReloadStats(nested)
            | Self::ReloadStatsEntry(nested)
            | Self::RemoteReloadStats(nested)
            | Self::ReloadActionInfo(nested)
            | Self::ReloadActionStats(nested)
            | Self::HealthReporter(nested)
            | Self::RateTcBws(nested)
            | Self::Fmsg(nested)
            | Self::NestedDevlink(nested)
            | Self::DevStats(nested) => nested.iter().all(Self::is_canonical),
            Self::PortFunction(nested) => {
                nested.iter().all(PortFunctionAttr::is_canonical)
            }
            Self::Stats(nested) => nested.iter().all(StatsAttr::is_canonical),
            Self::TrapMetadata(nested) => {
                nested.iter().all(TrapMetadataAttr::is_canonical)
            }
            _ => true,
        }
    }

    /// Whether `kind` is modelled by a dedicated variant.
    pub fn models_kind(kind: u16) -> bool {
        MODELLED_KINDS.contains(&kind)
    }

    /// The kinds this crate models, for tests and introspection.
    pub fn modelled_kinds() -> &'static [u16] {
        MODELLED_KINDS
    }
}

impl<'a, T: AsRef<[u8]> + ?Sized> Parseable<NlaBuffer<&'a T>> for DevlinkAttr {
    fn parse(buf: &NlaBuffer<&'a T>) -> Result<Self, DecodeError> {
        Self::parse_with_depth(buf, 0)
    }
}
