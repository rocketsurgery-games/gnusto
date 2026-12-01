---
id: gnusto-trs
title: Room :describe behaviors not used by look command
status: shorn
type: bug
priority: 2
created: '2026-01-14T21:26:12.030651-05:00'
---

Rooms can have :describe behaviors for dynamic room descriptions (e.g., @dead-storage in cs-basement.grue). However, get_room_description() in runtime.py only returns static ldesc, ignoring the dynamic behavior. The REPL look command should evaluate :describe if present.
