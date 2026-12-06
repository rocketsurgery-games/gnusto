---
id: gnusto-9eb3
title: 'Zork I: slain troll still listed in the Troll Room ("You see: troll") after its carcass disappears'
status: hairy
type: bug
priority: 3
created: '2026-12-06T18:18:25Z'
parent: gnusto-a0d0
tags:
- game-data
- zork1
---

#### 2026-12-06T18:25:17Z

*play-1*

games/zork1/cellar.grue: troll :dead true leaves @troll in the room and in :visible (@troll). Room shows 'You see: troll' after 'the carcass has disappeared'. Python shows it too.
