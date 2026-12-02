# Built-in art

The starter set shown in the art library's "Built-in" section. Every file here
was drawn for Beam Forge by `generate.py` (run it from the repo root with
`python crates/bf-core/art/generate.py crates/bf-core/art`) and is released
under the project's MIT licence (`LICENSE`). No third-party art is bundled.

Each SVG's `width` and `height` are in millimetres, so an item is placed at
that size. The folder an SVG is in is its category; `crates/bf-core/src/art.rs`
lists the files and embeds them in the build.
