---
id: gnusto-ac25
title: 'Lurking Horror: taking the fire axe prints nothing (no "Taken.")'
status: hairy
type: bug
priority: 3
created: '2026-12-06T18:18:27Z'
parent: gnusto-6d07
tags:
- game-data
- lurkinghorror
---

#### 2026-12-06T18:25:18Z

*play-1*

games/lurkinghorror/maintenance-man.grue ~line 283: the :take branch has (effects (move @axe @player) (success)) with no (narrate "Taken."). Tiny fix, left for its own change.
