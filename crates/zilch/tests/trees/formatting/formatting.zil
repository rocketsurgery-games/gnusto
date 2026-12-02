<ROUTINE EMPTY-BODY ()>
<ROUTINE NO-ARG-LIST <RTRUE>>
<ROUTINE ONE-LINER () <RTRUE>>
<ROUTINE ARGS-ALL (A B "AUX" C D "OPT" E F) <RTRUE>>
<ROUTINE OPT-ONLY (A "OPTIONAL" (B 1)) <RTRUE>>
<ROUTINE SHORT-NESTED () <PRINT <+ 1 2>>>
<ROUTINE BIG-CHILD () <COND (<VERB? TAKE> <RTRUE>)>>
<ROUTINE BIG-LIST-IN-FORM () <FOO (A B C)>>
<ROUTINE LONG-FLAT () <TELL "This string makes the flat form of this call longer than sixty chars" CR>>
<ROUTINE EXACT-60 () <TELL "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa">>
<ROUTINE EXACT-61 () <TELL "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa">>
<ROUTINE LONG-SINGLE () <TELL-ONLY-ONE-ELEMENT-WITH-A-VERY-LONG-NAME-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA>>
<ROUTINE EMPTY-FORMS () <> <FOO <> ()> ()>
<ROUTINE STRINGS () <TELL "back\\slash \"quote\" newline\n tab\t end" CR>>
<ROUTINE NUMBERS () <SETG X -5> <SETG Y 007> <SETG Z 1_000>>
<ROUTINE DEEP ()
  <COND (<AND <EQUAL? ,HERE ,KITCHEN> <FSET? ,LAMP ,ONBIT>>
         <COND (<PROB 50> <TELL "Deep one." CR>)
               (T <TELL "Deep two." CR> <RTRUE>)>)
        (T <RFALSE>)>>
<ROUTINE COMMENTED ()
  ;<IGNORED FORM>
  ;(IGNORED LIST)
  ;"ignored string"
  ;ATOM
  <TELL "kept" CR> ; line comment
  <RTRUE>>
<ROUTINE ESCAPED () <PUTP ,X P\?FOO P\.BAR> <FOO ,A\ B>>
<ROUTINE PREFIXES () <SETG X ,Y> <SET Z .W> <FOO %<BAR> !,BAZ>>
<ROUTINE UNICODE () <TELL "naïve ✓ café" CR>>
