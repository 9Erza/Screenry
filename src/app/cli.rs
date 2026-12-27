// SPDX-License-Identifier: GPL-3.0-only
//! Command line. All text through i18n.

use std::io::Write as _;

use super::i18n::I18n;
#[cfg(windows)]
use super::{commands, session::Session};

/// Product version. Single source: version.txt (checked by build.rs).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Returns the exit code: 0 done, 1 failed, 2 wrong arguments.
pub fn run(args: &[String]) -> u8 {
    let i18n = super::language();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (text, code) = match args[..] {
        ["--version"] => (format!("Screenry {VERSION}"), 0),
        #[cfg(windows)]
        [] => return super::tray::run(i18n),
        #[cfg(not(windows))]
        [] => (usage(&i18n), 0),
        _ => match command(&i18n, &args) {
            Some(Ok(text)) => (text, 0),
            Some(Err(text)) => (text, 1),
            None => (usage(&i18n), 2),
        },
    };
    print(&text);
    code
}

/// A closed pipe is not worth a panic.
pub fn print(text: &str) {
    let _ = writeln!(std::io::stdout(), "{text}");
}

fn usage(i18n: &I18n) -> String {
    i18n.t_args("cli.usage", &[("version", VERSION)])
}

/// Both results are text for the user; `None` = no such command.
#[cfg(windows)]
fn command(i18n: &I18n, args: &[&str]) -> Option<Result<String, String>> {
    let mut session = Session::open(i18n.clone());
    Some(match *args {
        ["--displays"] => session
            .monitors()
            .map(|monitors| report::displays(i18n, &monitors)),
        ["--profiles"] => Ok(commands::profiles(&mut session)),
        ["--save", name] => commands::save(&mut session, name),
        ["--apply", name] => commands::apply(&mut session, name),
        ["--restore-all"] => commands::restore_all(&mut session),
        ["--report"] => Ok(session.diagnostic()),
        _ => return None,
    })
}

#[cfg(not(windows))]
fn command(i18n: &I18n, _: &[&str]) -> Option<Result<String, String>> {
    Some(Err(i18n.t("error.platform").to_owned()))
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(super) mod report {
    use super::I18n;
    use crate::core::display::{Connector, Monitor, Serial};

    pub fn displays(i18n: &I18n, monitors: &[Monitor]) -> String {
        let count = monitors.len().to_string();
        let mut lines = vec![i18n.t_args("displays.title", &[("count", &count)])];
        for (index, monitor) in monitors.iter().enumerate() {
            lines.push(String::new());
            lines.push(title(i18n, index + 1, monitor));
            lines.extend(details(i18n, monitor).iter().map(|l| format!("   {l}")));
        }
        lines.join("\n")
    }

    fn title(i18n: &I18n, number: usize, monitor: &Monitor) -> String {
        let key = if monitor.mode.is_some_and(|m| m.is_main()) {
            "displays.name_main"
        } else {
            "displays.name"
        };
        let name = monitor.name.as_deref();
        let name = name.unwrap_or(i18n.t("displays.unnamed"));
        i18n.t_args(key, &[("number", &number.to_string()), ("name", name)])
    }

    fn details(i18n: &I18n, monitor: &Monitor) -> Vec<String> {
        let mut lines = vec![
            i18n.t(match monitor.mode {
                Some(_) => "displays.status_on",
                None => "displays.status_off",
            })
            .to_owned(),
            match &monitor.model {
                Some(model) => i18n.t_args(
                    "displays.model",
                    &[
                        ("manufacturer", &model.manufacturer),
                        ("product", &format!("{:04X}", model.product)),
                    ],
                ),
                None => i18n.t("displays.model_unknown").to_owned(),
            },
            i18n.t(match monitor.serial {
                Serial::Usable(_) => "displays.serial_usable",
                Serial::Missing => "displays.serial_missing",
                Serial::Unknown => "displays.serial_unknown",
            })
            .to_owned(),
        ];

        let connector = connector(i18n, monitor.connector);
        lines.push(i18n.t_args(
            "displays.connector",
            &[
                ("connector", &connector),
                ("instance", &monitor.connector_instance.to_string()),
            ],
        ));

        if let Some(mode) = monitor.mode {
            let refresh = mode.refresh_hz().map(|hz| number(i18n, hz));
            let refresh = refresh.unwrap_or_else(|| i18n.t("displays.unknown").to_owned());
            let rotation = format!("rotation.{}", mode.rotation);
            lines.extend([
                i18n.t_args(
                    "displays.resolution",
                    &[
                        ("width", &mode.width.to_string()),
                        ("height", &mode.height.to_string()),
                    ],
                ),
                i18n.t_args("displays.refresh", &[("hz", &refresh)]),
                i18n.t_args("displays.rotation", &[("rotation", i18n.t(&rotation))]),
                i18n.t_args(
                    "displays.position",
                    &[("x", &mode.x.to_string()), ("y", &mode.y.to_string())],
                ),
            ]);
        }
        lines
    }

    fn connector(i18n: &I18n, connector: Connector) -> String {
        let key = match connector {
            Connector::Vga => "connector.vga",
            Connector::Dvi => "connector.dvi",
            Connector::Hdmi => "connector.hdmi",
            Connector::DisplayPort => "connector.displayport",
            Connector::Internal => "connector.internal",
            Connector::Wireless => "connector.wireless",
            Connector::Adapter => "connector.adapter",
            Connector::Virtual => "connector.virtual",
            Connector::Other(code) => {
                return i18n.t_args("connector.other", &[("code", &code.to_string())]);
            }
        };
        i18n.t(key).to_owned()
    }

    /// At most two decimals, as Windows shows it: "59.94", "60".
    fn number(i18n: &I18n, value: f64) -> String {
        let text = format!("{value:.2}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        text.replace('.', i18n.t("number.decimal"))
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::core::display::{Mode, Model, OutputId, Scaling, SerialNumber};

        fn sample() -> Vec<Monitor> {
            let output = OutputId {
                adapter: (0, 1),
                target: 1,
            };
            let main = Monitor {
                output,
                name: Some("LG".into()),
                model: Some(Model {
                    manufacturer: "GSM".into(),
                    product: 0xBF,
                }),
                serial: Serial::Usable(SerialNumber("SECRET".into())),
                connector: Connector::DisplayPort,
                connector_instance: 2,
                mode: Some(Mode {
                    width: 2560,
                    height: 1440,
                    x: 0,
                    y: 0,
                    refresh: (60_000, 1001),
                    rotation: 90,
                    scaling: Scaling::Identity,
                }),
            };
            let off = Monitor {
                output,
                name: None,
                model: None,
                serial: Serial::Unknown,
                connector: Connector::Other(9),
                connector_instance: 0,
                mode: None,
            };
            vec![main, off]
        }

        #[test]
        fn english_report() {
            assert_eq!(
                displays(&I18n::load("en-US"), &sample()),
                "Connected monitors: 2

1. LG (main)
   Status: on
   Manufacturer and model (EDID): GSM, 00BF
   Usable serial number: yes
   Connector: DisplayPort, number in the system: 2
   Resolution: 2560 × 1440
   Refresh rate: 59.94 Hz
   Rotation: 90° (portrait)
   Position: 0, 0

2. Monitor without a name
   Status: connected, turned off in Windows
   Manufacturer and model (EDID): unknown
   Usable serial number: unknown, the monitor data (EDID) could not be read
   Connector: other (Windows code 9), number in the system: 0"
            );
        }

        #[test]
        fn polish_report_translates_every_line() {
            let text = displays(&I18n::load("pl-PL"), &sample());
            assert!(text.contains("1. LG (główny)"));
            assert!(text.contains("Odświeżanie: 59,94 Hz"));
            // A key without a translation would be shown as the key itself.
            assert!(!text.contains("displays.") && !text.contains("rotation."));
        }

        #[test]
        fn refresh_rate_has_no_needless_zeros() {
            let i18n = I18n::load("en-US");
            assert_eq!(number(&i18n, 60.0), "60");
            assert_eq!(number(&i18n, 143.973), "143.97");
            assert_eq!(number(&i18n, 119.8), "119.8");
        }
    }
}
