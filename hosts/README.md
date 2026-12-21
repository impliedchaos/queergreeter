# hosts/

Per-host overrides for the deployed config. `install.sh` (with
`--update-config` or `--with-config`) deploys `sample.config.toml` with
`hosts/<hostname>.toml` laid over it, where `<hostname>` is `uname -n` up to
the first dot (`JGREET_HOST=name ./install.sh ...` picks another file).

Only set what differs from the sample:

- a top-level key (`gap = 2`) or a `[section]` key (`[display]` `primary = ...`)
  replaces that line in the sample, comments kept, tagged with this file's name;
- any `[[pane]]` here replaces **all** of the sample's panes.

Preview the result without installing:

    ./target/release/jojessgreet --merge sample.config.toml hosts/yori.toml
