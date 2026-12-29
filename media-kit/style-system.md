# Runvil Dark Glass UI Style System

This document defines the repeatable visual language extracted from the six Runvil Nexus dark UI vignettes. Combine this core style block with any scene template under `templates/` or a concrete prompt under `prompts/`.

## Core aesthetic

Clean flat dark-mode software UI rendered with crisp subtle lighting and depth - never chunky physical hardware slabs, never thick extruded plastic or metal tablets floating in space, and never glossy cyberpunk neon. When showing software on its own (no device), render razor-thin flat windows with delicate hairline borders, subtle directional glow, and soft layered drop shadows, matching the original `research-in-context` image. When showing a real device (a phone or landscape tablet), show a real recognizable device chassis with realistic bezels, rounded metal frame, and natural proportions.

## Surface ladder and palette

- Backdrop void: `#0a0b0d` to `#151618`, overlaid with a faint uniform micro dot grid
- Primary window surface: flat matte dark charcoal `#17181b` with a delicate 1px `#35373f` border
- Flat overlay card, pop-up, or dialog surface: slightly lighter charcoal `#262629` layered cleanly with a thin hairline border and soft drop shadow (same flat plane as the parent window, never a thick tilted mini-tablet)
- Hairline dividers and inner borders: muted slate `#35373f`
- Ambient background glow and highlight row tint: warm burnt amber `#c4843a`
- Primary action button, active rail indicator, checkboxes, and leader lines: warm amber `#ebb062`
- Primary headlines and bright labels: warm off-white `#f5ecdd`
- Secondary metadata and subtitles: cool muted steel `#9fa4b0`
- Live status dot: bright green `#57df52` (or muted amber/sage if standardized later)
- Optional inline code syntax: muted sky blue for keywords, warm amber for type names, soft lavender for generic types, crisp off-white for identifiers

## Lighting and depth

- Razor-thin flat window edges - zero thick extruded side walls, zero metallic slab depth, zero tablet-like chassis around bare UI windows
- Subtle directional edge highlight: crisp thin cool silver-gray top/left hairline and faint warm amber glow along the lower-right outer edge
- Soft diagonal linear warm amber wash (`#c4843a`) anchored in the bottom-right corner and blending smoothly across roughly half to two-thirds of the background into near-black charcoal `#0e0f12` - always bottom-right regardless of window tilt, never a tight radial hotspot
- Elevation uses soft dark drop shadows and slight surface-value stepping (`#17181b` base to `#262629` overlay), keeping layered overlays visually flat and coplanar with the window

## Composition and typography

- Gentle three-quarter perspective tilt for standalone UI windows: left edge slightly taller and closer, receding gently toward the right (keep the same camera angle across a set)
- Simplified marketing UI density: one strong headline, one focused artifact (code snippet, quote, selection list, or card stack), and one clear primary action
- Typography: clean bold geometric sans-serif for headlines and UI copy, crisp monospace for `runvil / nexus`, tracked uppercase kickers, and code snippets
- Header branding: state `runvil / nexus` exactly once on the left of the header bar, with only `nexus` colored warm amber and `runvil /` in off-white

## Avatars

- ALWAYS rounded rectangles (square portraits with gently rounded corners, roughly 18 to 22 percent corner radius) - NEVER circles, NEVER ovals, NEVER pill-cropped faces
- Natural photographic headshots with calm studio lighting; pair distinct people when two header avatars appear side by side
- Lock reference portraits whenever a named person appears across more than one marketing image

## Hard constraints

- Never turn bare UI windows or pop-up overlays into thick 3D tablets or physical slabs with deep side bezels
- Never crop avatars into circles
- Spell every requested word, label, and code token verbatim and appear only once (avoid repeating `runvil / nexus`)
- Omit OS browser bars, URL fields, dock icons, taskbars, watermarks, stock badges, or placeholder gibberish
- Keep amber strictly reserved for focus, provenance, active state, and the primary action button
