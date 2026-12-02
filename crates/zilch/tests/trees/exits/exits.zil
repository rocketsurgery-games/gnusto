<ROOM HUB
    (IN ROOMS)
    (DESC "Hub")
    (NORTH TO A)
    (SOUTH TO B IF DOOR IS OPEN)
    (EAST TO C IF DOOR IS CLOSED)
    (WEST A)
    (NE PER NE-F)
    (NW PER MISSING-F)
    (SE NEXIT)
    (SW SORRY "No way.")
    (UP "The ceiling is too high.")
    (DOWN 42)
    (OUT TO)
    (IN TO A)
    (ACTION HUB-F)>
<ROOM A (IN ROOMS) (DESC "A") (SOUTH TO HUB) (UP A B C D) (DOWN <PLUS 1 2> "it's" 'x')>
<ROOM B (IN ROOMS) (DESC "B") (IN ROOMS) (OUT PER B-OUT)>
<ROOM C (IN LOCAL-GLOBALS) (SOUTH B)>
<ROOM D (IN ROOMS) (NORTH TO D IF A IS OPEN) (WEST NOPE) (NE 1 2 3 4)>
<ROUTINE HUB-F (RARG)
    <COND (<EQUAL? .RARG ,M-LOOK> <TELL "You are in the hub." CR>)>>
<ROUTINE NE-F ()
    <COND (<FSET? ,DOOR ,OPENBIT> <GOTO ,A>) (T <TELL "Blocked." CR> <RFALSE>)>>
<ROUTINE B-OUT ("AUX" X) <RETURN ,C>>
<ROUTINE UNUSED (A "OPT" B) <RTRUE>>
