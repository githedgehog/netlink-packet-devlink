// SPDX-License-Identifier: MIT

//! Property and regression tests for the devlink codec.
//!
//! Run with `cargo test --features bolero`.
#![cfg(feature = "bolero")]

use netlink_packet_core::{Emitable, Nla, NlaBuffer, NlasIterator, Parseable};
use netlink_packet_devlink::{constants::*, DevlinkAttr, DevlinkCmd};

/// Command numbers observed on the wire from `devlink(8)`.
///
/// The uapi header defines obsolete aliases as multi-line `#define`s whose
/// continuation lines are indistinguishable from enum entries. Counting those
/// as entries shifts everything after `ESWITCH_GET` by two, which silently
/// sends valid-looking requests to the wrong command -- `INFO_GET` became 53
/// instead of 51, and the kernel answered `EINVAL`/`EPERM` rather than
/// anything that pointed at the real cause.
///
/// `INFO_GET = 51` is `cmd=0x33` in a strace of `devlink dev info`.
#[test]
fn command_numbers_match_the_wire() {
    assert_eq!(DEVLINK_CMD_GET, 1);
    assert_eq!(DEVLINK_CMD_NEW, 3);
    assert_eq!(DEVLINK_CMD_PORT_GET, 5);
    assert_eq!(DEVLINK_CMD_PORT_NEW, 7);
    assert_eq!(DEVLINK_CMD_ESWITCH_GET, 29);
    assert_eq!(DEVLINK_CMD_ESWITCH_SET, 30);
    assert_eq!(DEVLINK_CMD_PARAM_GET, 38);
    assert_eq!(DEVLINK_CMD_PARAM_SET, 39);
    assert_eq!(DEVLINK_CMD_PARAM_NEW, 40);
    assert_eq!(DEVLINK_CMD_INFO_GET, 51);
}

/// The handle attributes every devlink object is addressed by.
#[test]
fn handle_attributes_encode_as_the_kernel_expects() {
    // Byte for byte what `devlink dev info pci/0000:02:00.0` sends.
    let attributes = vec![
        DevlinkAttr::BusName("pci".into()),
        DevlinkAttr::DevName("0000:02:00.0".into()),
    ];
    let mut buffer = vec![0u8; attributes.as_slice().buffer_len()];
    attributes.as_slice().emit(&mut buffer);

    assert_eq!(
        buffer,
        vec![
            // nla_len 8, nla_type 1 (BUS_NAME), "pci\0"
            0x08, 0x00, 0x01, 0x00, b'p', b'c', b'i', 0x00,
            // nla_len 17, nla_type 2 (DEV_NAME), "0000:02:00.0\0", padded
            0x11, 0x00, 0x02, 0x00, b'0', b'0', b'0', b'0', b':', b'0', b'2',
            b':', b'0', b'0', b'.', b'0', 0x00, 0x00, 0x00, 0x00,
        ]
    );
}

/// Command numbers survive a round trip through `u8`.
#[test]
fn command_roundtrip() {
    bolero::check!().with_type::<DevlinkCmd>().for_each(|cmd| {
        if let DevlinkCmd::Other(raw) = cmd {
            // An `Other` naming a modelled command re-parses as that command.
            if DevlinkCmd::from(*raw) != DevlinkCmd::Other(*raw) {
                return;
            }
        }
        assert_eq!(*cmd, DevlinkCmd::from(u8::from(*cmd)));
    });
}

/// A canonical attribute survives emit then parse unchanged.
#[test]
fn attribute_roundtrip() {
    bolero::check!()
        .with_type::<DevlinkAttr>()
        .for_each(|attribute| {
            if !attribute.is_canonical() {
                return;
            }
            let mut bytes = vec![0u8; attribute.buffer_len()];
            attribute.emit(&mut bytes);
            let buffer = NlaBuffer::new_checked(&bytes[..])
                .expect("emitted attribute must be a well-formed NLA");
            let parsed = DevlinkAttr::parse(&buffer)
                .expect("emitted attribute must parse back");
            assert_eq!(
                *attribute, parsed,
                "attribute did not survive a round trip"
            );
        });
}

/// Every modelled variant's kind is listed in `MODELLED_KINDS`.
#[test]
fn modelled_kinds_matches_kind() {
    bolero::check!()
        .with_type::<DevlinkAttr>()
        .for_each(|attribute| {
            if matches!(attribute, DevlinkAttr::Other(_)) {
                return;
            }
            // `kind()` may carry NLA_F_NESTED (PortFunction does, because
            // the kernel rejects that attribute without it). MODELLED_KINDS
            // holds bare type values, so mask before comparing.
            let kind = attribute.kind() & netlink_packet_core::NLA_TYPE_MASK;
            assert!(
                DevlinkAttr::models_kind(kind),
                "kind {kind} is missing from MODELLED_KINDS"
            );
        });
}

/// Arbitrary bytes must not panic the parser, and decoding must be idempotent.
#[test]
fn arbitrary_bytes_decode_idempotently() {
    fn parse_all(bytes: &[u8]) -> Option<Vec<DevlinkAttr>> {
        let mut out = Vec::new();
        for nla in NlasIterator::new(bytes) {
            out.push(DevlinkAttr::parse(&nla.ok()?).ok()?);
        }
        Some(out)
    }

    bolero::check!().with_type::<Vec<u8>>().for_each(|bytes| {
        let Some(attributes) = parse_all(&bytes[..]) else {
            return;
        };
        if !attributes.iter().all(DevlinkAttr::is_canonical) {
            return;
        }
        let mut emitted = vec![0u8; attributes.as_slice().buffer_len()];
        attributes.as_slice().emit(&mut emitted);
        let reparsed =
            parse_all(&emitted).expect("emitted attributes must parse back");
        assert_eq!(attributes, reparsed, "decoding was not idempotent");
    });
}

/// `struct nla_bitfield32` is eight bytes, not four.
///
/// Reload limits and actions-performed use it. Emitting four bytes -- the
/// obvious reading of "a u32 of flags" -- gets `EINVAL` from the kernel with
/// no hint as to why.
#[test]
fn bitfield32_is_eight_bytes() {
    use netlink_packet_devlink::{bit_of, Bitfield32};

    let attribute = DevlinkAttr::ReloadLimits(Bitfield32::set(bit_of(
        DEVLINK_RELOAD_LIMIT_NO_RESET,
    )));
    assert_eq!(attribute.value_len(), 8);

    let mut bytes = vec![0u8; attribute.buffer_len()];
    attribute.emit(&mut bytes);
    assert_eq!(
        bytes,
        vec![
            // nla_len 12, nla_type 155 (RELOAD_LIMITS)
            0x0c, 0x00, 0x9b, 0x00,
            // value = BIT(1), then selector = BIT(1)
            0x02, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00,
        ]
    );

    // The bit asserted is the enum value's *position*, not the value.
    assert_eq!(bit_of(DEVLINK_RELOAD_LIMIT_NO_RESET), 2);
}

/// A bit only takes effect when it is both set and selected.
#[test]
fn bitfield32_selection() {
    use netlink_packet_devlink::Bitfield32;

    let set = Bitfield32::set(0b0110);
    assert_eq!(set.selected(), 0b0110);
    assert!(set.has(1) && set.has(2) && !set.has(0));

    // Selected but deliberately cleared.
    let cleared = Bitfield32::clear(0b0110);
    assert_eq!(cleared.selected(), 0);
    assert!(!cleared.has(1));

    // Set but not selected: the kernel ignores it.
    let unselected = Bitfield32 {
        value: 0b0110,
        selector: 0,
    };
    assert_eq!(unselected.selected(), 0);
}

/// `DEVLINK_ATTR_STATS` children are numbered from **zero**, in their own
/// namespace.
///
/// This is the port-function hazard again, and worse: kind 1 is a `u64` of
/// received bytes here, but `DEVLINK_ATTR_BUS_NAME` -- a string -- in the main
/// space. Decoding a stats nest with `DevlinkAttr` does not mislabel a field,
/// it reads eight bytes of counter as a NUL-terminated string.
#[test]
fn stats_children_use_their_own_namespace() {
    use netlink_packet_devlink::StatsAttr;

    // nla_len 12, nla_type 1 (RX_BYTES in the stats space), then a u64.
    let bytes: [u8; 12] = [
        0x0c, 0x00, 0x01, 0x00, 0x39, 0x05, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let buffer = NlaBuffer::new_checked(&bytes[..]).unwrap();

    assert_eq!(StatsAttr::parse(&buffer).unwrap(), StatsAttr::RxBytes(1337));

    // The same bytes read through the main namespace claim to be a bus name.
    let wrong = DevlinkAttr::parse(&buffer).unwrap();
    assert!(
        matches!(wrong, DevlinkAttr::BusName(_)),
        "expected the main namespace to misread this, got {wrong:?}"
    );
}

/// `DEVLINK_ATTR_TRAP_METADATA` children are also numbered from zero, and are
/// flags: presence is the value and the payload is empty.
#[test]
fn trap_metadata_children_are_flags_from_zero() {
    use netlink_packet_devlink::TrapMetadataAttr;

    // Two zero-length attributes: kind 0 (IN_PORT) and kind 1 (FA_COOKIE).
    let bytes: [u8; 8] = [0x04, 0x00, 0x00, 0x00, 0x04, 0x00, 0x01, 0x00];
    let parsed: Vec<_> = NlasIterator::new(&bytes[..])
        .map(|nla| TrapMetadataAttr::parse(&nla.unwrap()).unwrap())
        .collect();

    assert_eq!(
        parsed,
        vec![TrapMetadataAttr::InPort, TrapMetadataAttr::FaCookie]
    );
}

/// A trap's stats nest survives a round trip through the full attribute type.
#[test]
fn stats_nest_roundtrips_inside_an_attribute() {
    use netlink_packet_devlink::StatsAttr;

    let attribute = DevlinkAttr::Stats(vec![
        StatsAttr::RxPackets(7),
        StatsAttr::RxBytes(4096),
        StatsAttr::RxDropped(0),
    ]);
    let mut bytes = vec![0u8; attribute.buffer_len()];
    attribute.emit(&mut bytes);

    let buffer = NlaBuffer::new_checked(&bytes[..]).unwrap();
    assert_eq!(DevlinkAttr::parse(&buffer).unwrap(), attribute);
}

/// The trap command numbers, checked against the wire like the rest.
#[test]
fn trap_command_numbers_match_the_wire() {
    assert_eq!(DEVLINK_CMD_TRAP_GET, 61);
    assert_eq!(DEVLINK_CMD_TRAP_SET, 62);
    assert_eq!(DEVLINK_CMD_TRAP_NEW, 63);
    assert_eq!(DEVLINK_CMD_TRAP_GROUP_GET, 65);
    assert_eq!(DEVLINK_CMD_TRAP_POLICER_GET, 69);
}
