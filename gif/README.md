# gif/

Drop GIFs here as `<name>.gif` (letters, digits, `.`, `_`, `-`).
`install.sh` lists them and renders each to
`/var/cache/jojessgreet/clips/<name>.jgclip`; use one in a pane with
`anim = "gif"`, `file = "<name>"` and optionally
`fit = "contain" | "cover" | "stretch"`. Preview first with
`./gif-prerender.sh <name> [--fit cover] [--pulse]` from the repo root.
