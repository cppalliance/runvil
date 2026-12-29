# Prompt 01 - Research in Context (v2 - Flat UI + Rounded-Rectangle Avatars)

- Target benchmark: `.preview/research-in-context.jpg`
- Wireframe guide (optional `reference_image_paths` input): `.preview/01-research-in-context.png`
- Aspect ratio: `16:9` (closest supported standard ratio to original 1.60:1)
- Batch size: 10 concurrent generations

## Prompt

A flat, razor-thin dark-mode software UI illustration styled with crisp studio shading - NOT a physical tablet, NOT a hardware slab, and with NO thick extruded side edges or bezels. The entire scene sits on a near-black charcoal backdrop (`#151618`) fading smoothly via a broad diagonal linear wash from deep dark charcoal in the upper-left into a subtle warm burnt-amber glow (`#c4843a`) in the bottom-right corner, spanning roughly half to two-thirds of the background (never a tight concentrated radial spot). A faint uniform micro dot grid sits across the backdrop.

Centered in the frame is a single flat dark charcoal desktop application window (`#17181b`, rounded corners, delicate 1px hairline outer border catching a subtle silver-gray highlight along the top and left and faint warm amber bounce at the bottom right). It is shown with a gentle perspective tilt so the left edge is slightly taller and closer and the window recedes subtly to the right. The outer edge is paper-thin like a flat software screenshot tilted slightly in perspective, with no thick side wall or metal frame.

At the top of the window is a slim header bar separated below by a 1px `#35373f` hairline divider:
- Far left: one bright green status dot (`#57df52`), followed ONCE (do not repeat it anywhere else) by the single lowercase monospace string `runvil / nexus` where `runvil /` is warm off-white `#f5ecdd` and only `nexus` is warm amber `#ebb062`.
- Far right: a small thin-outlined pill button reading `Review`, two small side-by-side rounded-rectangle photographic headshot avatars (square portraits with rounded corners - NEVER circles; left avatar is a smiling bearded man, right avatar is a smiling dark-haired woman), and three thin window control icons (minimize dash, square, close X).

Along the left interior side is a narrow vertical icon rail separated by a vertical 1px hairline, with five thin outline icons stacked top to bottom: a plain document icon, an active list-document icon outlined in a thin warm amber rounded square with a short glowing amber vertical indicator bar on its far left edge, a magnifying glass search icon, a chat bubble icon, and a gear icon.

Main workspace area to the right of the rail:
- Small tracked uppercase monospace kicker in muted gray `#9fa4b0`: `PLAN / REVISION 1`
- Bold geometric sans-serif headline in warm off-white `#f5ecdd`: `A shared conversation format`
- Author row: a small rounded-rectangle photographic headshot avatar (square with gently rounded corners, NEVER a circle) of a smiling bearded man with short brown hair, beside bold off-white text `Vinnie`
- Thin 1px horizontal hairline divider
- Bold subheading in warm off-white: `Message blocks`
- Muted steel-gray subtitle: `Keep each block in its original order.`
- Recessed dark rounded-rectangle code block card with a 1px `#35373f` border containing four lines of crisp monospace Rust code:
  1. `pub struct MessageBlock {` (`pub struct` soft sky blue, `MessageBlock` warm amber `#ebb062`)
  2. `    pub text: String,` (`pub` soft sky blue, `text:` off-white, `String` soft lavender)
  3. `    pub signature: Option<String>,` highlighted inside a subtle warm burnt-amber translucent horizontal band (`pub` soft sky blue, `signature:` cream off-white, `Option<String>` soft lavender), ending with a tiny glowing solid amber circle dot right after the trailing comma
  4. `}`

A thin, crisp, softly glowing warm amber leader line (`#ebb062`) runs from that amber dot on line 3, bends diagonally up-right, and connects straight into the left edge of the flat overlay card.

Layered flat over the right side of the window on the exact same perspective plane is a flat dark pop-up overlay card (`#262629`, rounded corners, delicate 1px hairline border with subtle silver-gray and warm amber rim light, and a soft dark drop shadow onto the canvas below). The overlay card is completely flat software UI - NO thick slab edge, NO tablet bezel, NO extruded 3D side wall. Inside the overlay card from top to bottom:
- Header row: a rounded-rectangle photographic headshot avatar (square with rounded corners, NEVER a circle) of a friendly bearded man with short curly dark hair, bold off-white name `Michael`, and muted gray subtitle `submitted research`
- Thin 1px horizontal hairline divider
- Document row: a small thin white document outline icon beside bold off-white title `Replaying a provider conversation` and muted gray metadata `Revision 2 · Section 3`
- Thin 1px horizontal hairline divider
- Two clean lines of off-white sans-serif body text: `The second request can fail if you drop an empty block carrying a signature.`
- Bottom action row: one solid warm amber rounded-rectangle button (`#ebb062`) with bold near-black text `Add to Context`, beside quiet muted off-white text `Read`

Crisp, legible typography, clean subtle shading, soft low-key lighting without glare across text. Every avatar in the entire image is a rounded rectangle, never a circle. Exact spelling of every word and line of code, `runvil / nexus` appears exactly once in the header, no browser URL bar, no hands, no keyboard, no watermarks.

## Iteration log

- v1 (baseline): Pure text test (10 concurrent). Captured palette, lighting, dot grid, amber leader line, and code syntax accurately, but produced 3 major defects: (1) thick slab/tablet edges on both the window and overlay card, (2) circular avatars instead of rounded rectangles, and (3) repeated `runvil / nexus` twice in the header on 6 of 10 rolls. Also `04` mismatched Michael's face and `05`/`08`/`10` duplicated the male header avatar.
- v2 (drafted): Removed all slab/hardware/3D-extrusion wording, explicitly mandated flat razor-thin windows and flat coplanar overlays with drop shadows only, locked ALL avatars to rounded rectangles (explicitly forbidding circles), and consolidated `runvil / nexus` into one single-occurrence instruction. Ready to pair with `.preview/01-research-in-context.png`.
