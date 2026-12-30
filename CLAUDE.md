# Working on Slagfall

Read `CONTRIBUTING.md` for the checks, the review rules and the rules for code and assets. Read `docs/layout.md` before touching a folder, because each one belongs to a lead.

- Never push to `main`. Open a pull request from a branch named after your area, such as `planet/height-map`.
- Never review or merge your own pull request. The review group merges.
- Never weaken a check, skip a test or change repository settings to get something merged.
- This repository is public. Do not commit secrets, personal details or private links.
- `ROADMAP.md` sets the order of work. Do not build features from a later milestone early.
- The newest `godot` crate checked (0.5.6) has API levels up to 4.7. An extension built for 4.7 is expected to load in Godot 4.8, but nobody has tested that here yet.
