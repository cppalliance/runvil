# Runvil Artwork Kit

Reusable prompt system for generating dark glass 3D UI marketing artwork in the Runvil Nexus visual language. Copy this directory directly into the repository once the prompt grammar is locked.

## Layout

- `products.md` - Finished-state marketing brief describing Runvil Agent, Runvil Workshop, Runvil Assistant, Teach Pad, Runvil Nexus, and cross-product speech-to-text for website copy, READMEs, and artwork.
- `facts/` - Internal single-source-of-truth product facts (not user-facing) separating what ships today from design/target intent across all five products: `facts/README.md`, `facts/runvil-agent.md`, `facts/runvil-workshop.md`, `facts/runvil-assistant.md`, `facts/teachpad.md`, and `facts/runvil-nexus.md`.
- `style-system.md` - Core visual DNA shared by every image: surfaces, palette, lighting, flat glass shading, typography, amber discipline, chrome rules, and negative constraints.
- `templates/` - Modular scene blocks you pair with `style-system.md` for different product surfaces:
  - `templates/desktop-window.md` - Full tilted desktop application window
  - `templates/popup-and-callout.md` - Primary window with an elevated floating pop-up or contextual callout card
  - `templates/dialog.md` - Focused modal or confirmation dialog over a dimmed dark UI layer
  - `templates/phone-app.md` - Smartphone displaying the same dark glass mobile interface
  - `templates/tablet-landscape.md` - Landscape iPad held in someone's hands displaying the dark glass workspace
- `prompts/` - Versioned, standalone prompts tuned against specific target frames. Start with `prompts/01-research-in-context.md`.
- `wireframes/` - Python generators (`build_wireframes.py`, `build_tilt_comparison.py`) that emit dark color-coded, text-free, avatar-free layout guides into `.preview/` (`01-research-in-context.png` through `06-tablet-landscape.png`, `wireframe-sheet.png`, `tilt-comparison.png`). Pass the matching wireframe as a reference image to lock geometry, flat-edge depth, amber placement, and rounded-rectangle avatar slots.
- `.preview/` - Gitignored directory for generated wireframes, benchmark images (`research-in-context.jpg`), and comparison sheets.

## Generation workflow

1. Start from `style-system.md` plus one scene template from `templates/`, or open a complete prompt in `prompts/`.
2. Generate 10 variants concurrently using the exact same prompt so you can judge reliability, not a lucky roll.
3. Mark which variants work and which fail (text accuracy, bevel crispness, amber discipline, perspective tilt, aspect ratio, face naturalism).
4. Tighten only the specific phrasing that caused recurring misses, record the change in the prompt file's iteration log, and run another batch of 10.
5. Keep reference portraits locked when a named person appears across more than one marketing asset.
