// SPDX-License-Identifier: MIT

//! Roughly `devlink dev show`, `devlink dev info`, `devlink dev eswitch show`
//! and `devlink dev param show`.
//!
//! ```sh
//! cargo run --example devlink_info
//! ```
//!
//! No privileges needed for the read side.

use futures::stream::StreamExt;
use genetlink::new_connection;
use netlink_packet_core::{
    NetlinkMessage, NetlinkPayload, NLM_F_ACK, NLM_F_DUMP, NLM_F_REQUEST,
};
use netlink_packet_devlink::{DevlinkAttr, DevlinkCmd, DevlinkMessage};
use netlink_packet_generic::GenlMessage;

/// Send one devlink command and collect the payloads it answers with.
async fn request(
    handle: &mut genetlink::GenetlinkHandle,
    cmd: DevlinkCmd,
    attributes: Vec<DevlinkAttr>,
    dump: bool,
) -> Result<Vec<DevlinkMessage>, Box<dyn std::error::Error>> {
    let mut header = netlink_packet_core::NetlinkHeader::default();
    // A dump is terminated by NLMSG_DONE. A `doit` is not terminated by
    // anything unless NLM_F_ACK is set, so without it the response stream
    // never ends and the caller hangs after reading the single reply.
    header.flags = if dump {
        NLM_F_REQUEST | NLM_F_DUMP
    } else {
        NLM_F_REQUEST | NLM_F_ACK
    };
    let message = NetlinkMessage::new(
        header,
        GenlMessage::from_payload(DevlinkMessage::new(cmd, attributes)).into(),
    );

    let mut responses = handle.request(message).await?;
    let mut collected = Vec::new();
    while let Some(result) = responses.next().await {
        match result?.payload {
            NetlinkPayload::InnerMessage(inner) => {
                collected.push(inner.payload)
            }
            NetlinkPayload::Error(e) if e.code.is_some() => {
                return Err(format!("{e}").into())
            }
            _ => {}
        }
    }
    Ok(collected)
}

/// Pull a string attribute out of a message.
fn string(message: &DevlinkMessage, want: fn(&DevlinkAttr) -> bool) -> String {
    message
        .attributes
        .iter()
        .find(|a| want(a))
        .and_then(|a| match a {
            DevlinkAttr::BusName(s)
            | DevlinkAttr::DevName(s)
            | DevlinkAttr::InfoDriverName(s)
            | DevlinkAttr::InfoSerialNumber(s) => Some(s.clone()),
            _ => None,
        })
        .unwrap_or_else(|| "-".into())
}

/// Flatten one of the nested version tables into name/value pairs.
fn versions(attributes: &[DevlinkAttr], want: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for attribute in attributes {
        let nested = match (attribute, want) {
            (DevlinkAttr::InfoVersionFixed(v), "fixed") => v,
            (DevlinkAttr::InfoVersionRunning(v), "running") => v,
            (DevlinkAttr::InfoVersionStored(v), "stored") => v,
            _ => continue,
        };
        let mut name = None;
        let mut value = None;
        for field in nested {
            match field {
                DevlinkAttr::InfoVersionName(v) => name = Some(v.clone()),
                DevlinkAttr::InfoVersionValue(v) => value = Some(v.clone()),
                _ => {}
            }
        }
        if let (Some(name), Some(value)) = (name, value) {
            out.push((name, value));
        }
    }
    out
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (connection, mut handle, _) = new_connection()?;
    tokio::spawn(connection);

    let devices =
        request(&mut handle, DevlinkCmd::Get, Vec::new(), true).await?;
    println!("{} devlink device(s)", devices.len());

    for device in &devices {
        let bus = string(device, |a| matches!(a, DevlinkAttr::BusName(_)));
        let dev = string(device, |a| matches!(a, DevlinkAttr::DevName(_)));
        println!("\n{bus}/{dev}   (reply cmd {:?})", device.cmd);

        let handle_attrs = vec![
            DevlinkAttr::BusName(bus.clone()),
            DevlinkAttr::DevName(dev.clone()),
        ];

        // --- firmware versions ---
        match request(
            &mut handle,
            DevlinkCmd::InfoGet,
            handle_attrs.clone(),
            false,
        )
        .await
        {
            Ok(infos) => {
                for info in &infos {
                    println!(
                        "  driver {}  serial {}",
                        string(info, |a| matches!(
                            a,
                            DevlinkAttr::InfoDriverName(_)
                        )),
                        string(info, |a| matches!(
                            a,
                            DevlinkAttr::InfoSerialNumber(_)
                        )),
                    );
                    for kind in ["fixed", "running", "stored"] {
                        for (name, value) in versions(&info.attributes, kind) {
                            println!("    {kind:<8} {name:<28} {value}");
                        }
                    }
                }
            }
            Err(e) => println!("  info unavailable: {e}"),
        }

        // --- eswitch mode ---
        match request(
            &mut handle,
            DevlinkCmd::EswitchGet,
            handle_attrs.clone(),
            false,
        )
        .await
        {
            Ok(eswitches) => {
                for eswitch in &eswitches {
                    for attribute in &eswitch.attributes {
                        match attribute {
                            DevlinkAttr::EswitchMode(m) => {
                                println!("  eswitch mode      {m:?}")
                            }
                            DevlinkAttr::EswitchInlineMode(m) => {
                                println!("  eswitch inline    {m}")
                            }
                            DevlinkAttr::EswitchEncapMode(m) => {
                                println!("  eswitch encap     {m}")
                            }
                            _ => {}
                        }
                    }
                }
            }
            Err(e) => println!("  eswitch unavailable: {e}"),
        }

        // --- parameters ---
        match request(&mut handle, DevlinkCmd::ParamGet, handle_attrs, true)
            .await
        {
            Ok(params) => {
                println!("  {} parameter(s)", params.len());
                for param in params.iter().take(6) {
                    for attribute in &param.attributes {
                        let DevlinkAttr::Param(fields) = attribute else {
                            continue;
                        };
                        let mut name = None;
                        let mut ty = None;
                        for field in fields {
                            match field {
                                DevlinkAttr::ParamName(v) => {
                                    name = Some(v.clone())
                                }
                                DevlinkAttr::ParamType(v) => ty = Some(*v),
                                _ => {}
                            }
                        }
                        if let Some(name) = name {
                            println!("    param {name:<28} {ty:?}");
                        }
                    }
                }
            }
            Err(e) => println!("  params unavailable: {e}"),
        }
    }

    Ok(())
}
