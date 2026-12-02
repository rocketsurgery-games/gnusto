---
id: gnusto-c05b
title: Per-entity :style override (alongside :rdesc on rooms/objects)
status: hairy
type: feature
priority: 4
created: '2026-06-20T21:14:56Z'
depends_on:
- gnusto-a920
---

FOLLOW-UP from ntr.24 discussion. Allow specializing the render style on a SPECIFIC entity, declared on the room/object alongside :rdesc/:render, e.g. (object @vat :style "...extra framing..."). Composition layers between kind-style and the entity brief: base :prompt + kind :prompt (ntr.24) + entity :style + :rdesc brief. Design: add an optional :style str field to the entity model; parse in room+object forms; thread through build_render_manifest (carry on RenderManifestEntry) and assemble_brief(visual_style, brief, kind, entity_style); filfre uses it. Deferred from ntr.24 to keep that change focused (touches entity schema + manifest).

#### 2026-12-02T03:50:09Z

*rust-port-planner*

Port freeze ([gnusto-6d07](/gnusto/yaks/6d/gnusto-6d07.md)): no new work in Python during the Rust port. Build it on the Rust render manifest [gnusto-a920](/gnusto/yaks/a9/gnusto-a920.md).
