//! Configuration: `/etc/jojessgreet/config.toml` by default. A missing file
//! means defaults; a broken one also means defaults plus a warning the UI can
//! show, because a greeter that refuses to start locks people out.

use std::path::Path;

use serde::Deserialize;

use crate::sessions::split_exec;

pub const DEFAULT_PATH: &str = "/etc/jojessgreet/config.toml";

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Session id (`.desktop` file stem) or name preselected for new users.
    pub default_session: String,
    /// Session ids (`.desktop` stems) never to list.
    pub hide_sessions: Vec<String>,
    /// Prefix for X sessions; must start the client by absolute path.
    pub x_wrapper: String,
    /// `auto`, `truecolor`, `256` or `console`.
    pub profile: String,
    /// Animation frame rate; 0 turns animations off.
    pub fps: u32,
    /// Where remembered users/sessions live.
    pub cache_dir: String,
    pub display: DisplayConfig,
    #[serde(rename = "pane")]
    pub panes: Vec<PaneConfig>,
}

/// Monitors, for the X11 launch path. See `display.rs`.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct DisplayConfig {
    /// Main display, by xrandr name (`DisplayPort-2`, not the kernel's `DP-3`).
    pub primary: String,
    /// Same picture on every connected display.
    pub mirror: bool,
    /// One picture stretched across all usable displays, side by side.
    /// Wins over `mirror` when both are on.
    pub span: bool,
    /// Wanted mode; displays without it are skipped if any has it, else every
    /// display uses its preferred mode.
    pub mode: String,
}

impl Default for DisplayConfig {
    fn default() -> Self {
        DisplayConfig {
            primary: "DisplayPort-2".into(),
            mirror: true,
            span: false,
            mode: "1920x1080".into(),
        }
    }
}

/// A pane, positioned in percent of the screen (0..=100). Panes may run under
/// the login box; the box is drawn on top with a blank background.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PaneConfig {
    pub anim: String,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    /// `console`, `blocks`, `braille` or `all`; the animation's choice if unset.
    pub glyphs: Option<String>,
    /// Draw a thin border around the pane (default true).
    #[serde(default = "yes")]
    pub border: bool,
}

fn yes() -> bool {
    true
}

impl PaneConfig {
    pub(crate) fn new(anim: &str, x: u16, y: u16, w: u16, h: u16) -> Self {
        PaneConfig {
            anim: anim.into(),
            x,
            y,
            w,
            h,
            glyphs: None,
            border: true,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Config {
            default_session: "i3".into(),
            // LightDM's stub: `Exec=default` only means something to LightDM.
            hide_sessions: vec!["lightdm-xsession".into()],
            x_wrapper: "startx /usr/bin/env".into(),
            profile: "auto".into(),
            fps: 30,
            cache_dir: "/var/cache/jojessgreet".into(),
            display: DisplayConfig::default(),
            // The 4-pane sketch. Matrix and doom fire will take the bottom
            // slots once they exist.
            panes: vec![
                PaneConfig::new("life", 10, 10, 25, 25),
                PaneConfig::new("plasma", 70, 10, 25, 25),
                PaneConfig::new("plasma", 10, 65, 25, 25),
                PaneConfig::new("life", 70, 65, 25, 25),
                PaneConfig::new("fire", 37, 65, 26, 25),
            ],
        }
    }
}

impl Config {
    /// Loads `path`. Returns the config and any warnings to show.
    pub fn load(path: &Path) -> (Config, Vec<String>) {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Config::default(), vec![]),
            Err(e) => (
                Config::default(),
                vec![format!(
                    "can't read {}: {e}; using defaults",
                    path.display()
                )],
            ),
        }
    }

    pub fn parse(text: &str) -> (Config, Vec<String>) {
        let cfg: Config = match toml::from_str(text) {
            Ok(c) => c,
            Err(e) => {
                let first = e.to_string().lines().next().unwrap_or_default().to_string();
                return (
                    Config::default(),
                    vec![format!("config error: {first}; using defaults")],
                );
            }
        };
        let mut warnings = Vec::new();
        let mut cfg = cfg;
        if cfg.x_wrapper_args().is_none_or(|a| a.is_empty()) {
            warnings.push(format!("bad x_wrapper {:?}; using default", cfg.x_wrapper));
            cfg.x_wrapper = Config::default().x_wrapper;
        }
        if jgreet_render::Profile::from_name(&cfg.profile).is_none() && cfg.profile != "auto" {
            warnings.push(format!("unknown profile {:?}; using auto", cfg.profile));
            cfg.profile = "auto".into();
        }
        cfg.fps = cfg.fps.min(60);
        let ok_mode = cfg.display.mode.split_once('x').is_some_and(|(w, h)| {
            w.parse::<u16>().is_ok_and(|w| w > 0) && h.parse::<u16>().is_ok_and(|h| h > 0)
        });
        if !ok_mode {
            warnings.push(format!(
                "bad display.mode {:?}; using 1920x1080",
                cfg.display.mode
            ));
            cfg.display.mode = DisplayConfig::default().mode;
        }
        cfg.panes.retain(|p| {
            let ok_anim = matches!(p.anim.as_str(), "life" | "plasma" | "fire");
            let ok_glyphs = p
                .glyphs
                .as_deref()
                .is_none_or(|g| jgreet_render::GlyphSet::from_name(g).is_some());
            if !ok_anim {
                warnings.push(format!("unknown animation {:?}; pane skipped", p.anim));
            } else if !ok_glyphs {
                warnings.push(format!("unknown glyphs {:?}; pane skipped", p.glyphs));
            }
            ok_anim && ok_glyphs
        });
        for p in &mut cfg.panes {
            p.x = p.x.min(100);
            p.y = p.y.min(100);
            p.w = p.w.min(100 - p.x);
            p.h = p.h.min(100 - p.y);
        }
        (cfg, warnings)
    }

    pub fn x_wrapper_args(&self) -> Option<Vec<String>> {
        split_exec(&self.x_wrapper)
    }

    pub fn profile(&self) -> jgreet_render::Profile {
        jgreet_render::Profile::from_name(&self.profile)
            .unwrap_or_else(jgreet_render::Profile::detect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_is_default() {
        assert_eq!(Config::parse(""), (Config::default(), vec![]));
    }

    #[test]
    fn sample_config_parses_cleanly() {
        let text = include_str!("../../../sample.config.toml");
        let (cfg, warnings) = Config::parse(text);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(cfg.default_session, "i3");
        assert_eq!(cfg.panes.len(), 5);
    }

    #[test]
    fn pane_border_defaults_on_and_can_be_disabled() {
        let (cfg, w) = Config::parse(
            "[[pane]]\nanim = \"life\"\nx = 0\ny = 0\nw = 10\nh = 10\n\
             [[pane]]\nanim = \"plasma\"\nx = 0\ny = 0\nw = 10\nh = 10\nborder = false\n",
        );
        assert!(w.is_empty(), "{w:?}");
        assert!(cfg.panes[0].border);
        assert!(!cfg.panes[1].border);
    }

    #[test]
    fn sample_panes_match_built_in_defaults() {
        let (cfg, _) = Config::parse(include_str!("../../../sample.config.toml"));
        assert_eq!(cfg.panes, Config::default().panes);
    }

    #[test]
    fn broken_config_falls_back_with_warning() {
        let (cfg, w) = Config::parse("default_session = [");
        assert_eq!(cfg, Config::default());
        assert_eq!(w.len(), 1);
        let (_, w) = Config::parse("typo_key = 1");
        assert_eq!(w.len(), 1);
    }

    #[test]
    fn bad_values_are_fixed_up() {
        let (cfg, w) = Config::parse(
            r#"
            x_wrapper = "startx \"unterminated"
            profile = "hdr"
            fps = 500
            [[pane]]
            anim = "life"
            x = 90
            y = 0
            w = 50
            h = 200
            [[pane]]
            anim = "doom"
            x = 0
            y = 0
            w = 10
            h = 10
            "#,
        );
        assert_eq!(w.len(), 3, "{w:?}");
        assert_eq!(cfg.x_wrapper, "startx /usr/bin/env");
        assert_eq!(cfg.profile, "auto");
        assert_eq!(cfg.fps, 60);
        assert_eq!(cfg.panes.len(), 1);
        assert_eq!((cfg.panes[0].w, cfg.panes[0].h), (10, 100));
    }
}
