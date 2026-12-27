// SPDX-License-Identifier: GPL-3.0-only
//! Connected monitors: raw system data in, our own types out.

use std::fmt;

use serde::{Deserialize, Serialize};

/// One monitor output. Valid until a restart, so it is never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct OutputId {
    /// Graphics adapter: high and low part of its LUID.
    pub adapter: (i32, u32),
    pub target: u32,
}

/// Which outputs are on, and how. Outputs that are not listed are off.
pub type Layout = Vec<(OutputId, Mode)>;

/// One possible connection of a picture source to a monitor output, as the
/// system lists it.
#[derive(Debug, Clone)]
pub struct RawPath {
    pub output: OutputId,
    /// Something is connected to the output.
    pub available: bool,
    /// DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY
    pub technology: i32,
    /// Only for an active path.
    pub mode: Option<RawMode>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawMode {
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    /// Numerator and denominator, in Hz.
    pub refresh: (u32, u32),
    /// DISPLAYCONFIG_ROTATION
    pub rotation: i32,
    /// DISPLAYCONFIG_SCALING
    pub scaling: i32,
}

/// What the system knows about the monitor on an output. The default value
/// means that nothing could be read.
#[derive(Debug, Clone, Default)]
pub struct RawMonitor {
    pub name: String,
    /// The output is switched on by force, with no monitor on it.
    pub forced: bool,
    /// Manufacturer and product code, as the system returns them.
    pub edid_ids: Option<(u16, u16)>,
    pub connector_instance: u32,
    pub edid: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    pub output: OutputId,
    pub name: Option<String>,
    pub model: Option<Model>,
    pub serial: Serial,
    pub connector: Connector,
    /// As the system numbers it. The documentation gives 0 to the only connector
    /// of a type, but the AMD driver was seen to number three of them 0, 4 and 8.
    pub connector_instance: u32,
    /// `None`: connected, but turned off in the system.
    pub mode: Option<Mode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    /// Three letters, e.g. "GSM".
    pub manufacturer: String,
    pub product: u16,
}

/// Private: written to the user's own profiles only, never to a screen or a log.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SerialNumber(pub String);

impl fmt::Debug for SerialNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("(hidden)")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Serial {
    Usable(SerialNumber),
    /// Empty, a placeholder, or the same in two monitors.
    Missing,
    /// The EDID could not be read.
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Connector {
    Vga,
    Dvi,
    Hdmi,
    DisplayPort,
    Internal,
    Wireless,
    /// A graphics adapter outside the computer, e.g. a USB dock.
    Adapter,
    Virtual,
    Other(i32),
}

/// How the picture fills a screen of another resolution. Not the size of text
/// and windows (DPI).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scaling {
    Identity,
    Centered,
    Stretched,
    AspectRatio,
    Custom,
    /// The system chooses.
    Preferred,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    /// Numerator and denominator in Hz; (0, 0) = unknown.
    pub refresh: (u32, u32),
    /// 0, 90, 180 or 270 degrees.
    pub rotation: u32,
    pub scaling: Scaling,
}

impl Mode {
    /// Windows places the main monitor at (0, 0).
    pub fn is_main(&self) -> bool {
        (self.x, self.y) == (0, 0)
    }

    pub fn refresh_hz(&self) -> Option<f64> {
        let (n, d) = self.refresh;
        (n > 0 && d > 0).then(|| f64::from(n) / f64::from(d))
    }

    /// The same picture. The system may write the same refresh rate as another
    /// fraction. Scaling is left out: without a need for it, the system reports
    /// a value of its own.
    fn same(&self, other: &Self) -> bool {
        let place = |m: &Self| (m.width, m.height, m.x, m.y, m.rotation);
        // A rate chosen from the list of Windows is a whole number, while the
        // monitor may run at e.g. 143.97.
        let whole = self.refresh.1 == 1 || other.refresh.1 == 1;
        let close = if whole { 1.0 } else { 0.02 };
        let refresh = match (self.refresh_hz(), other.refresh_hz()) {
            (Some(a), Some(b)) => (a - b).abs() < close,
            _ => true,
        };
        place(self) == place(other) && refresh
    }
}

/// The layout the monitors have now.
pub fn layout(monitors: &[Monitor]) -> Layout {
    monitors
        .iter()
        .filter_map(|m| Some((m.output, m.mode?)))
        .collect()
}

pub fn same_layout(a: &Layout, b: &Layout) -> bool {
    a.len() == b.len()
        && a.iter()
            .all(|(output, mode)| b.iter().any(|(o, m)| o == output && m.same(mode)))
}

/// One entry per connected monitor: the main one first, turned off ones last.
/// `describe` reads the details of one output.
pub fn monitors(paths: &[RawPath], describe: impl Fn(&RawPath) -> RawMonitor) -> Vec<Monitor> {
    // The system lists every source with every output. One output = one monitor,
    // and its active path carries the mode.
    let mut outputs: Vec<&RawPath> = Vec::new();
    for path in paths.iter().filter(|p| p.available) {
        let known = outputs.iter_mut().find(|o| o.output == path.output);
        match known {
            Some(output) if output.mode.is_none() => *output = path,
            Some(_) => {}
            None => outputs.push(path),
        }
    }

    let described: Vec<(&RawPath, RawMonitor, Option<SerialNumber>)> = outputs
        .into_iter()
        .map(|path| (path, describe(path)))
        .filter(|(_, raw)| !raw.forced)
        .map(|(path, raw)| {
            let serial = raw.edid.as_deref().and_then(serial_number);
            (path, raw, serial)
        })
        .collect();

    let mut monitors: Vec<Monitor> = described
        .iter()
        .map(|(path, raw, serial)| {
            let same = described
                .iter()
                .filter(|(_, r, s)| (r.edid_ids, s) == (raw.edid_ids, serial))
                .count();
            monitor(path, raw, serial.clone().filter(|_| same == 1))
        })
        .collect();
    monitors.sort_by_key(|m| (m.mode.is_none(), !m.mode.is_some_and(|mode| mode.is_main())));
    monitors
}

fn monitor(path: &RawPath, raw: &RawMonitor, serial: Option<SerialNumber>) -> Monitor {
    // The name comes from the monitor: no control characters on the console.
    let name: String = raw.name.chars().filter(|c| !c.is_control()).collect();
    let name = name.trim();
    Monitor {
        output: path.output,
        name: (!name.is_empty()).then(|| name.to_owned()),
        model: raw.edid_ids.map(|(manufacturer, product)| Model {
            manufacturer: manufacturer_code(manufacturer),
            product,
        }),
        serial: match (&raw.edid, serial) {
            (None, _) => Serial::Unknown,
            (_, Some(number)) => Serial::Usable(number),
            (_, None) => Serial::Missing,
        },
        connector: connector(path.technology),
        connector_instance: raw.connector_instance,
        mode: path.mode.map(|m| Mode {
            width: m.width,
            height: m.height,
            x: m.x,
            y: m.y,
            refresh: if m.refresh.0 > 0 && m.refresh.1 > 0 {
                m.refresh
            } else {
                (0, 0)
            },
            // 1..=4 are the only documented values.
            rotation: match m.rotation {
                2 => 90,
                3 => 180,
                4 => 270,
                _ => 0,
            },
            scaling: match m.scaling {
                1 => Scaling::Identity,
                2 => Scaling::Centered,
                3 => Scaling::Stretched,
                4 => Scaling::AspectRatio,
                5 => Scaling::Custom,
                _ => Scaling::Preferred,
            },
        }),
    }
}

/// Three letters of five bits each, stored in the EDID with the high byte first.
fn manufacturer_code(raw: u16) -> String {
    let id = raw.swap_bytes();
    [10, 5, 0]
        .map(|shift| char::from(b'@' + ((id >> shift) & 0x1F) as u8))
        .iter()
        .collect()
}

fn connector(technology: i32) -> Connector {
    match technology {
        0 => Connector::Vga,
        4 => Connector::Dvi,
        5 => Connector::Hdmi,
        10 | 18 => Connector::DisplayPort, // 18: tunnelled through USB4
        6 | 11 | 13 | i32::MIN => Connector::Internal,
        15 => Connector::Wireless,
        16 => Connector::Adapter,
        17 => Connector::Virtual,
        other => Connector::Other(other),
    }
}

/// Serial number from the first EDID block. `None` when the block is damaged or
/// both fields are empty or a known placeholder.
fn serial_number(edid: &[u8]) -> Option<SerialNumber> {
    const HEADER: [u8; 8] = [0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0];
    let block = edid.get(..128)?;
    let sum = block.iter().fold(0u8, |sum, b| sum.wrapping_add(*b));
    if block[..8] != HEADER || sum != 0 {
        return None;
    }

    let number = u32::from_le_bytes([block[12], block[13], block[14], block[15]]);
    let number = (![0, 0x0101_0101, u32::MAX].contains(&number)).then_some(number);

    // Four 18-byte descriptors; type 0xFF is the serial number as text, padded
    // with a line feed and spaces.
    let text = block[54..126]
        .as_chunks::<18>()
        .0
        .iter()
        .find(|d| d[..4] == [0, 0, 0, 0xFF])
        .and_then(|d| d[5..].split(|b| *b == b'\n').next())
        .map(|t| String::from_utf8_lossy(t).trim().to_owned())
        // "0000000000000" and the like are placeholders; so is an empty text.
        .filter(|t| t.chars().any(|c| !t.starts_with(c)));

    // Both fields: a monitor may share one of them with others of its model.
    (number.is_some() || text.is_some()).then(|| {
        SerialNumber(format!(
            "{:08X}-{}",
            number.unwrap_or(0),
            text.unwrap_or_default()
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISPLAYPORT: i32 = 10;
    const HDMI: i32 = 5;
    /// "GSM", as Windows returns it.
    const GSM: u16 = 0x6D1E;

    fn path(target: u32, technology: i32, mode: Option<RawMode>) -> RawPath {
        RawPath {
            output: OutputId {
                adapter: (0, 7),
                target,
            },
            available: true,
            technology,
            mode,
        }
    }

    fn mode(x: i32, y: i32) -> Option<RawMode> {
        Some(RawMode {
            width: 2560,
            height: 1440,
            x,
            y,
            refresh: (143_970, 1000),
            rotation: 1,
            scaling: 1,
        })
    }

    fn edid(number: u32, text: Option<&str>) -> Option<Vec<u8>> {
        let mut block = vec![0u8; 128];
        block[..8].copy_from_slice(&[0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0]);
        block[12..16].copy_from_slice(&number.to_le_bytes());
        if let Some(text) = text {
            block[72..77].copy_from_slice(&[0, 0, 0, 0xFF, 0]);
            block[77..90].fill(b' ');
            block[77..77 + text.len()].copy_from_slice(text.as_bytes());
            block[77 + text.len()] = b'\n';
        }
        let sum = block.iter().fold(0u8, |sum, b| sum.wrapping_add(*b));
        block[127] = 0u8.wrapping_sub(sum);
        Some(block)
    }

    fn raw(name: &str, product: u16, instance: u32, edid: Option<Vec<u8>>) -> RawMonitor {
        RawMonitor {
            name: name.into(),
            forced: false,
            edid_ids: Some((GSM, product)),
            connector_instance: instance,
            edid,
        }
    }

    #[test]
    fn one_monitor() {
        let paths = [path(1, DISPLAYPORT, mode(0, 0))];
        let list = monitors(&paths, |_| raw("LG", 0x5BBF, 0, edid(0, Some("ABC123"))));
        assert_eq!(
            list,
            [Monitor {
                output: paths[0].output,
                name: Some("LG".into()),
                model: Some(Model {
                    manufacturer: "GSM".into(),
                    product: 0x5BBF,
                }),
                serial: Serial::Usable(SerialNumber("00000000-ABC123".into())),
                connector: Connector::DisplayPort,
                connector_instance: 0,
                mode: Some(Mode {
                    width: 2560,
                    height: 1440,
                    x: 0,
                    y: 0,
                    refresh: (143_970, 1000),
                    rotation: 0,
                    scaling: Scaling::Identity,
                }),
            }]
        );
    }

    #[test]
    fn two_different_monitors_main_first() {
        let mut second = mode(-1440, 0);
        if let Some(m) = &mut second {
            m.rotation = 2;
        }
        let paths = [
            path(1, HDMI, second),
            path(2, DISPLAYPORT, mode(0, 0)),
            // The same outputs again with another source, and an empty port.
            path(1, HDMI, None),
            path(2, DISPLAYPORT, None),
            RawPath {
                available: false,
                ..path(3, HDMI, None)
            },
        ];
        let list = monitors(&paths, |p| match p.output.target {
            1 => raw("Side", 1, 1, edid(77, None)),
            _ => raw("Main", 2, 0, edid(78, None)),
        });
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name.as_deref(), Some("Main"));
        assert!(list[0].mode.is_some_and(|m| m.is_main()));
        assert_eq!(list[1].connector, Connector::Hdmi);
        assert_eq!(list[1].connector_instance, 1);
        assert!(
            list[1]
                .mode
                .is_some_and(|m| m.rotation == 90 && !m.is_main())
        );
        assert!(list.iter().all(|m| matches!(m.serial, Serial::Usable(_))));
        assert!(!format!("{list:?}").contains("0000004D"), "hidden");
    }

    #[test]
    fn two_identical_monitors_without_a_serial_number() {
        let paths = [
            path(1, DISPLAYPORT, mode(0, 0)),
            path(2, DISPLAYPORT, mode(2560, 0)),
        ];
        let read = |edid: Option<Vec<u8>>| {
            monitors(&paths, |p| raw("Twin", 9, p.output.target, edid.clone()))
                .iter()
                .map(|m| (m.connector_instance, m.serial.clone()))
                .collect::<Vec<_>>()
        };
        let both = |serial: Serial| vec![(1, serial.clone()), (2, serial)];
        assert_eq!(read(edid(0, None)), both(Serial::Missing));
        // A number shared by both does not tell them apart either.
        assert_eq!(read(edid(5, Some("ABC123"))), both(Serial::Missing));
        assert_eq!(read(None), both(Serial::Unknown));
    }

    #[test]
    fn inactive_monitor_is_listed_once_and_last() {
        let paths = [
            path(1, HDMI, None),
            path(1, HDMI, None),
            path(2, DISPLAYPORT, None),
            path(2, DISPLAYPORT, mode(0, 0)),
        ];
        let list = monitors(&paths, |p| {
            raw(&p.output.target.to_string(), 1, 0, edid(3, None))
        });
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name.as_deref(), Some("2"));
        assert_eq!(list[1].name.as_deref(), Some("1"));
        assert_eq!(list[1].mode, None);
    }

    #[test]
    fn forced_output_without_a_monitor_is_not_listed() {
        let forced = RawMonitor {
            forced: true,
            ..RawMonitor::default()
        };
        assert!(monitors(&[path(1, HDMI, mode(0, 0))], |_| forced.clone()).is_empty());
    }

    #[test]
    fn layouts_are_the_same_in_any_order_and_with_another_fraction() {
        let paths = [path(1, HDMI, mode(0, 0)), path(2, HDMI, mode(2560, 0))];
        let a = layout(&monitors(&paths, |_| RawMonitor::default()));
        let mut b: Layout = a.iter().rev().copied().collect();
        b[0].1.refresh = (287_940, 2000);
        b[0].1.scaling = Scaling::Preferred;
        assert!(same_layout(&a, &b));
        b[0].1.refresh = (143_900, 1000);
        assert!(!same_layout(&a, &b), "another refresh rate");
        assert!(!same_layout(&a, &b[1..].to_vec()), "one monitor less");
    }

    #[test]
    fn placeholder_and_damaged_serial_numbers_do_not_count() {
        let usable = |edid: Option<Vec<u8>>| edid.is_some_and(|e| serial_number(&e).is_some());
        assert!(usable(edid(123, None)));
        assert!(usable(edid(0, Some("ABC123"))));
        assert!(!usable(edid(0, None)));
        assert!(!usable(edid(0x0101_0101, Some("0000000000"))));
        assert!(!usable(edid(u32::MAX, Some(""))));

        let mut damaged = edid(123, None).unwrap();
        damaged[20] ^= 1;
        assert_eq!(serial_number(&damaged), None);
        assert_eq!(serial_number(&damaged[..60]), None);
    }
}
