//! Monitor planning for the X11 launch path. `contrib/x11-session.sh` pipes
//! `xrandr --query` into `jojessgreet --xrandr-plan`, which prints the xrandr
//! arguments to apply. Output names are xrandr's: on Intel they match the
//! kernel's (`eDP-1`), on amdgpu they don't (`DisplayPort-2` = kernel `DP-3`).
//!
//! Policy (`[display]` in the config):
//! - The wanted `mode` (default 1920x1080): if any connected display offers
//!   it, only displays that offer it are used, all at that mode. Otherwise
//!   every display uses its preferred mode.
//! - `primary` (default `eDP-1`) is the main display if it's usable
//!   under the rule above; else the first usable one.
//! - `mirror = true` (default): every other usable display shows the same
//!   picture (`--same-as`). `mirror = false`: only the primary is on.
//! - `span = true` (default off): usable displays side by side, primary
//!   leftmost, one wide picture. Wins over `mirror`.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    pub name: String,
    pub modes: Vec<String>,
    /// The mode xrandr marks preferred (`+`), else the first listed.
    pub preferred: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    Primary {
        mode: String,
    },
    Mirror {
        mode: String,
        of: String,
    },
    /// Placed to the right of `right_of` (span).
    Beside {
        mode: String,
        right_of: String,
    },
    Off,
}

/// Connected outputs from `xrandr --query` text, in xrandr's order.
pub fn parse_xrandr(text: &str) -> Vec<Output> {
    let mut outputs: Vec<Output> = Vec::new();
    let mut current: Option<usize> = None;
    for line in text.lines() {
        if line.starts_with(char::is_whitespace) {
            let Some(i) = current else { continue };
            let mut fields = line.split_whitespace();
            let Some(mode) = fields.next() else { continue };
            if !mode.contains('x') {
                continue;
            }
            let o = &mut outputs[i];
            if o.preferred.is_none() && fields.any(|f| f.contains('+')) {
                o.preferred = Some(mode.to_string());
            }
            o.modes.push(mode.to_string());
        } else {
            current = None;
            let mut fields = line.split_whitespace();
            if let (Some(name), Some("connected")) = (fields.next(), fields.next()) {
                outputs.push(Output {
                    name: name.to_string(),
                    modes: Vec::new(),
                    preferred: None,
                });
                current = Some(outputs.len() - 1);
            }
        }
    }
    for o in &mut outputs {
        if o.preferred.is_none() {
            o.preferred = o.modes.first().cloned();
        }
    }
    outputs
}

pub fn plan(
    outputs: &[Output],
    primary: &str,
    mirror: bool,
    span: bool,
    wanted: &str,
) -> Vec<(String, Role)> {
    let has = |o: &Output| o.modes.iter().any(|m| m == wanted);
    let any_wanted = outputs.iter().any(has);
    let usable = |o: &Output| {
        if any_wanted {
            has(o)
        } else {
            o.preferred.is_some()
        }
    };
    let mode_for = |o: &Output| {
        if any_wanted {
            wanted.to_string()
        } else {
            o.preferred.clone().unwrap_or_default()
        }
    };

    let main = outputs
        .iter()
        .find(|o| o.name == primary && usable(o))
        .or_else(|| outputs.iter().find(|o| usable(o)));

    // Span: each usable display to the right of the previous one.
    let mut last = main.map(|m| m.name.clone());
    outputs
        .iter()
        .map(|o| {
            let role = match main {
                Some(m) if m.name == o.name => Role::Primary { mode: mode_for(o) },
                Some(_) if span && usable(o) => {
                    let right_of = last.replace(o.name.clone()).unwrap_or_default();
                    Role::Beside {
                        mode: mode_for(o),
                        right_of,
                    }
                }
                Some(m) if mirror && usable(o) => Role::Mirror {
                    mode: mode_for(o),
                    of: m.name.clone(),
                },
                _ => Role::Off,
            };
            (o.name.clone(), role)
        })
        .collect()
}

/// xrandr arguments for a plan, primary first.
pub fn xrandr_args(plan: &[(String, Role)]) -> Vec<String> {
    let mut args = Vec::new();
    let mut push = |a: &[&str]| args.extend(a.iter().map(|s| s.to_string()));
    for (name, role) in plan {
        if let Role::Primary { mode } = role {
            push(&[
                "--output",
                name,
                "--primary",
                "--mode",
                mode,
                "--pos",
                "0x0",
            ]);
        }
    }
    for (name, role) in plan {
        match role {
            Role::Primary { .. } => {}
            Role::Mirror { mode, of } => push(&["--output", name, "--mode", mode, "--same-as", of]),
            Role::Beside { mode, right_of } => {
                push(&["--output", name, "--mode", mode, "--right-of", right_of]);
            }
            Role::Off => push(&["--output", name, "--off"]),
        }
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    /// niwaishi's `xrandr --query`, trimmed, 2026-12-20.
    const NIWAISHI: &str = "\
Screen 0: minimum 320 x 200, current 3072 x 1728, maximum 16384 x 16384
DisplayPort-0 disconnected (normal left inverted right x axis y axis)
DisplayPort-1 connected primary (normal left inverted right x axis y axis)
   3840x2160     30.00 +  29.97
   2560x1440     59.95
   1920x1080     60.00    59.94
DisplayPort-2 connected 3072x1728+0+0 (normal left inverted right x axis y axis) 696mm x 391mm
   3840x2160     60.00 +  30.00
   3072x1728     60.00*
   1920x1080     60.00    50.00
HDMI-A-0 connected (normal left inverted right x axis y axis)
   1920x1080     60.00 +  50.00
   1280x720      60.00
DisplayPort-1-3 disconnected (normal left inverted right x axis y axis)
";

    #[test]
    fn parses_connected_outputs() {
        let o = parse_xrandr(NIWAISHI);
        let names: Vec<_> = o.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names, ["DisplayPort-1", "DisplayPort-2", "HDMI-A-0"]);
        assert_eq!(o[1].preferred.as_deref(), Some("3840x2160"));
        assert!(o[1].modes.contains(&"3072x1728".to_string()));
        assert_eq!(o[2].modes, ["1920x1080", "1280x720"]);
    }

    #[test]
    fn mirrors_all_at_1080p_with_displayport_2_primary() {
        let p = plan(
            &parse_xrandr(NIWAISHI),
            "DisplayPort-2",
            true,
            false,
            "1920x1080",
        );
        assert_eq!(
            xrandr_args(&p).join(" "),
            "--output DisplayPort-2 --primary --mode 1920x1080 --pos 0x0 \
             --output DisplayPort-1 --mode 1920x1080 --same-as DisplayPort-2 \
             --output HDMI-A-0 --mode 1920x1080 --same-as DisplayPort-2"
        );
    }

    #[test]
    fn span_places_displays_side_by_side_primary_first() {
        let p = plan(
            &parse_xrandr(NIWAISHI),
            "DisplayPort-2",
            true,
            true,
            "1920x1080",
        );
        assert_eq!(
            xrandr_args(&p).join(" "),
            "--output DisplayPort-2 --primary --mode 1920x1080 --pos 0x0 \
             --output DisplayPort-1 --mode 1920x1080 --right-of DisplayPort-2 \
             --output HDMI-A-0 --mode 1920x1080 --right-of DisplayPort-1"
        );
    }

    #[test]
    fn no_mirror_turns_others_off() {
        let p = plan(
            &parse_xrandr(NIWAISHI),
            "DisplayPort-2",
            false,
            false,
            "1920x1080",
        );
        assert_eq!(
            xrandr_args(&p).join(" "),
            "--output DisplayPort-2 --primary --mode 1920x1080 --pos 0x0 \
             --output DisplayPort-1 --off --output HDMI-A-0 --off"
        );
    }

    #[test]
    fn skips_displays_without_the_mode_and_moves_primary() {
        let text = "\
DisplayPort-2 connected
   1280x1024     60.00 +
HDMI-A-0 connected
   1920x1080     60.00 +
";
        let p = plan(
            &parse_xrandr(text),
            "DisplayPort-2",
            true,
            false,
            "1920x1080",
        );
        assert_eq!(p[0], ("DisplayPort-2".into(), Role::Off));
        assert_eq!(
            p[1],
            (
                "HDMI-A-0".into(),
                Role::Primary {
                    mode: "1920x1080".into()
                }
            )
        );
    }

    #[test]
    fn falls_back_to_preferred_modes() {
        let text = "\
A connected
   1280x1024     60.00 +
B connected
   2560x1440     60.00 +
";
        let p = plan(&parse_xrandr(text), "B", true, false, "1920x1080");
        assert_eq!(
            p[1].1,
            Role::Primary {
                mode: "2560x1440".into()
            }
        );
        assert_eq!(
            p[0].1,
            Role::Mirror {
                mode: "1280x1024".into(),
                of: "B".into()
            }
        );
    }

    #[test]
    fn nothing_connected_means_no_args() {
        assert!(
            xrandr_args(&plan(
                &parse_xrandr("Screen 0: x\n"),
                "X",
                true,
                false,
                "1920x1080"
            ))
            .is_empty()
        );
    }
}
