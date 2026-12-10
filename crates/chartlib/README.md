# chartlib

Shared chart document contract and HTML renderer built on Lightweight Charts 5.0.8 and Web Awesome 3.14.0.

- `render_interactive_html`: multi-ticker interactive viewer fetching `data/<symbol>.json` (used by `bins/cryptobot`).
- `render_fixed_html`: standalone single-chart HTML embedding data inline, hiding interactive pickers, honoring `title`/`subtitle`/`display_symbol`, and flipping `data-chart-state="ready"` after series data finishes rendering (used by `bins/algotrap-mcp render-chart`).

See [docs/roadmap.md](docs/roadmap.md) for active package work and verification commands.
