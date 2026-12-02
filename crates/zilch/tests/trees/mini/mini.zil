"MINI for the zilch tests: the mini game from tests/zil/test_extractor.py"
<INSERT-FILE "parts">
<CONSTANT TITLE "Mini Adventure">
<GLOBAL SCORE 0>
<DIRECTIONS NORTH SOUTH>

<ROOM START-ROOM
    (IN ROOMS)
    (DESC "You are at the start")
    (NORTH TO END-ROOM)>

<ROOM END-ROOM
    (IN ROOMS)
    (DESC "The end room")
    (SOUTH TO START-ROOM)>

<OBJECT LAMP
    (IN START-ROOM)
    (DESC "A lamp")
    (FLAGS TAKEBIT)>

<ROUTINE V-LOOK ()
    <TELL "You look around.">>

<SYNTAX LOOK = V-LOOK>
