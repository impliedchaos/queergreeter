# gif/

Drop GIFs here as `<name>.gif` (letters, digits, `.`, `_`, `-`).
`install.sh` lists them and renders each to
`/var/cache/jojessgreet/clips/<name>.jgclip`; use one in a pane with
`anim = "gif"` and `file = "<name>"`. Preview first with
`target/release/jgreet-prerender --preview gif/<name>.gif`.
