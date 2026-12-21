//! Display planning for the Wayland launch path: which connected outputs to
//! light up, at what mode, and which ones mirror which. Reads connector state
//! from `/sys/class/drm` (no DRM ioctls, no root needed) and can emit a
//! weston.ini (weston's DRM backend: `mode=`, `mode=off`, `clone-of=`).
//!
//! Policy (`[display]` in the config):
//! - `mirror = true` (default): the same picture on every display. If any
//!   connected display offers `mode` (default 1920x1080), use exactly those, at
//!   that mode; displays without it are turned off. If none offers it, use
//!   every display at its preferred mode.
//! - `mirror = false`: only the primary display.
//! - The primary is the first chosen display (sorted by card, then name).
//!   Clones must be on the primary's card (one GPU can't clone another's
//!   output), so displays on other cards are turned off.

use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connector {
    /// e.g. `card0`
    pub card: String,
    /// e.g. `DP-2`, `HDMI-A-1`
    pub name: String,
    /// Modes as the kernel lists them, preferred first (`3840x2160`).
    pub modes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    Primary { mode: String },
    Clone { of: String },
    Off,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub outputs: Vec<(Connector, Role)>,
}

/// Connected connectors under `root` (normally `/sys/class/drm`).
pub fn probe(root: &Path) -> Vec<Connector> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return vec![];
    };
    let mut out: Vec<Connector> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let file = e.file_name().into_string().ok()?;
            let (card, name) = file.split_once('-')?;
            if !card.starts_with("card") || name.starts_with("Writeback") {
                return None;
            }
            let status = std::fs::read_to_string(e.path().join("status")).ok()?;
            if status.trim() != "connected" {
                return None;
            }
            let modes = std::fs::read_to_string(e.path().join("modes")).unwrap_or_default();
            Some(Connector {
                card: card.to_string(),
                name: name.to_string(),
                modes: modes.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(),
            })
        })
        .collect();
    out.sort_by(|a, b| (&a.card, &a.name).cmp(&(&b.card, &b.name)));
    out
}

pub fn plan(connectors: &[Connector], mirror: bool, wanted: &str) -> Plan {
    let usable: Vec<&Connector> = connectors.iter().filter(|c| !c.modes.is_empty()).collect();
    let has_wanted = |c: &Connector| c.modes.iter().any(|m| m == wanted);
    let any_wanted = usable.iter().any(|c| has_wanted(c));

    let primary = if any_wanted {
        usable.iter().find(|c| has_wanted(c))
    } else {
        usable.first()
    }
    .copied();

    let outputs = connectors
        .iter()
        .map(|c| {
            let role = match primary {
                Some(p) if p == c => Role::Primary {
                    mode: if any_wanted { wanted.to_string() } else { c.modes[0].clone() },
                },
                Some(p) if mirror
                    && c.card == p.card
                    && !c.modes.is_empty()
                    && (!any_wanted || c.modes.iter().any(|m| m == wanted)) =>
                {
                    Role::Clone { of: p.name.clone() }
                }
                _ => Role::Off,
            };
            (c.clone(), role)
        })
        .collect();
    Plan { outputs }
}

impl Plan {
    pub fn primary(&self) -> Option<&Connector> {
        self.outputs
            .iter()
            .find(|(_, r)| matches!(r, Role::Primary { .. }))
            .map(|(c, _)| c)
    }

    /// The DRM device weston/wlroots should use (`/dev/dri/cardN`).
    pub fn device(&self) -> Option<String> {
        self.primary().map(|c| format!("/dev/dri/{}", c.card))
    }

    /// `[output]` sections for weston's DRM backend.
    pub fn weston_ini(&self) -> String {
        let mut s = String::from("[core]\nshell=kiosk-shell.so\nidle-time=0\n\n[shell]\nlocking=false\n");
        for (c, role) in &self.outputs {
            s.push_str(&format!("\n[output]\nname={}\n", c.name));
            match role {
                Role::Primary { mode } => s.push_str(&format!("mode={mode}\n")),
                Role::Clone { of } => s.push_str(&format!("clone-of={of}\n")),
                Role::Off => s.push_str("mode=off\n"),
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn(card: &str, name: &str, modes: &[&str]) -> Connector {
        Connector {
            card: card.into(),
            name: name.into(),
            modes: modes.iter().map(|m| m.to_string()).collect(),
        }
    }

    /// This machine (niwaishi), 2026-12-20.
    fn niwaishi() -> Vec<Connector> {
        vec![
            conn("card0", "DP-2", &["3840x2160", "1920x1080", "1280x720"]),
            conn("card0", "DP-3", &["3840x2160", "2560x1440", "1920x1080"]),
            conn("card0", "HDMI-A-1", &["1920x1080", "1280x720"]),
        ]
    }

    #[test]
    fn mirrors_everything_at_1080p() {
        let p = plan(&niwaishi(), true, "1920x1080");
        let roles: Vec<_> = p.outputs.iter().map(|(_, r)| r.clone()).collect();
        assert_eq!(
            roles,
            [
                Role::Primary { mode: "1920x1080".into() },
                Role::Clone { of: "DP-2".into() },
                Role::Clone { of: "DP-2".into() },
            ]
        );
        assert_eq!(p.device().as_deref(), Some("/dev/dri/card0"));
        let ini = p.weston_ini();
        assert!(ini.contains("name=DP-2\nmode=1920x1080\n"));
        assert!(ini.contains("name=HDMI-A-1\nclone-of=DP-2\n"));
    }

    #[test]
    fn skips_displays_without_the_wanted_mode() {
        let mut c = niwaishi();
        c.push(conn("card0", "DP-1", &["1280x1024"]));
        c.sort_by(|a, b| a.name.cmp(&b.name));
        let p = plan(&c, true, "1920x1080");
        assert_eq!(p.outputs[0].0.name, "DP-1");
        assert_eq!(p.outputs[0].1, Role::Off);
        assert_eq!(p.primary().unwrap().name, "DP-2");
    }

    #[test]
    fn falls_back_to_preferred_modes() {
        let c = vec![conn("card0", "DP-1", &["1280x1024"]), conn("card0", "DP-2", &["2560x1440"])];
        let p = plan(&c, true, "1920x1080");
        assert_eq!(p.outputs[0].1, Role::Primary { mode: "1280x1024".into() });
        assert_eq!(p.outputs[1].1, Role::Clone { of: "DP-1".into() });
    }

    #[test]
    fn no_mirror_lights_only_the_primary() {
        let p = plan(&niwaishi(), false, "1920x1080");
        let on = p.outputs.iter().filter(|(_, r)| *r != Role::Off).count();
        assert_eq!(on, 1);
    }

    #[test]
    fn other_gpus_are_turned_off() {
        let mut c = niwaishi();
        c.push(conn("card1", "HDMI-A-2", &["1920x1080"]));
        let p = plan(&c, true, "1920x1080");
        assert_eq!(p.outputs[3].1, Role::Off);
    }

    #[test]
    fn nothing_connected() {
        let p = plan(&[], true, "1920x1080");
        assert!(p.primary().is_none() && p.device().is_none());
    }

    #[test]
    fn probes_a_fake_sysfs() {
        let d = std::env::temp_dir().join(format!("jgreet-drm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for (n, status, modes) in [
            ("card0-DP-2", "connected", "3840x2160\n1920x1080\n"),
            ("card0-DP-1", "disconnected", ""),
            ("card0-Writeback-1", "unknown", ""),
            ("card1-HDMI-A-2", "connected", "1920x1080\n"),
        ] {
            std::fs::create_dir_all(d.join(n)).unwrap();
            std::fs::write(d.join(n).join("status"), format!("{status}\n")).unwrap();
            std::fs::write(d.join(n).join("modes"), modes).unwrap();
        }
        std::fs::create_dir_all(d.join("renderD128")).unwrap();
        let c = probe(&d);
        let names: Vec<_> = c.iter().map(|c| format!("{}-{}", c.card, c.name)).collect();
        assert_eq!(names, ["card0-DP-2", "card1-HDMI-A-2"]);
        assert_eq!(c[0].modes, ["3840x2160", "1920x1080"]);
        let _ = std::fs::remove_dir_all(&d);
    }
}
