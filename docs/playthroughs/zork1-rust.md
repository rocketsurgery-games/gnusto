# Zork I on the Rust harness: natural-language playthrough

- Harness: `gnusto games/zork1 --plain --debug` (Rust, `rust-port` 30edef5), model `anthropic/claude-sonnet-5-5` (default).
- Played by agent `play-1` for yak `gnusto-be5e`, in 19 checkpointed segments (`/save` and `/load`), one segment at a time, reading each result before choosing the next.
- **122 natural-language commands.** Reached: house, trap door, cellar, troll killed, painting, dam drained (matchbook, wrench, screwdriver), platinum bar, trunk of jewels, rope, Dome Room, torch, bell, book, candles, exorcism at Hades, crystal skull. Four treasures are in the trophy case (painting, trunk of jewels, platinum bar, crystal skull). No death or win; the game was not finished, and the grue never got a chance because the lit torch kept the dark rooms lit.
- The transcript below is a clean replay of each segment from the checkpoint that the original (debug) session saved. `zork1-rust-debug.log` is the original session with the parsed actions (`(do @x :verb)`). Because the model is stochastic, the two differ in a few places (for example, "check my inventory" printed nothing in the debug session and the room view in the replay; "take the trunk of jewels" in segment 9 did not walk north in the replay).
- Parser summary and failures: see `docs/playthroughs/SUMMARY-gnusto-be5e.md`.

---

ZORK I: The Great Underground Empire. You are standing in an open field west of a white house, with a boarded front door. There is a small mailbox here.

=== West of House ===

You are standing in an open field west of a white house, with a boarded front door.

Exits: North of House, South of House, Forest, West of House, Stone Barrow
You see: small mailbox

> look around


=== West of House ===

You are standing in an open field west of a white house, with a boarded front door.

Exits: North of House, South of House, Forest, West of House, Stone Barrow
You see: small mailbox

> open the mailbox and read whatever's inside

Opened.
"WELCOME TO ZORK! ZORK is a game of adventure, danger, and low cunning. In it you will explore some of the most amazing territory ever seen by mortals. No computer should be without one!"

> try the front door of the house

The door cannot be opened.

> walk around the house to the back


=== Behind House ===

You are behind the white house. A path leads into the forest to the east. In one corner of the house there is a small window which is slightly ajar.

Exits: North of House, South of House, Clearing, Kitchen

> force the kitchen window open and climb inside

With great effort, you open the window far enough to allow entry.

=== Kitchen ===

You are in the kitchen of the white house. A table seems to have been used recently for the preparation of food. A passage leads to the west and a dark staircase can be seen leading upward. A dark chimney leads down and to the east is a small window which is slightly ajar.

Exits: Living Room, Attic, Behind House
You see: brown sack, glass bottle, quantity of water

> have a look around the kitchen and see what's in the sack


=== Kitchen ===

You are in the kitchen of the white house. A table seems to have been used recently for the preparation of food. A passage leads to the west and a dark staircase can be seen leading upward. A dark chimney leads down and to the east is a small window which is slightly ajar.

Exits: Living Room, Attic, Behind House
You see: brown sack, glass bottle, quantity of water
Opened.

> grab the sack and the bottle

Taken.
Taken.

> head west into the living room


=== Living Room ===

You are in the living room. There is a doorway to the east, a wooden door with strange gothic lettering to the west, which appears to be nailed shut, a trophy case, and a large oriental rug in the center of the room.

Exits: Kitchen, Strange Passage, Cellar
You see: trophy case, brass lantern, sword
Carrying: brown sack, lunch, clove of garlic, glass bottle, quantity of water

> grab the lamp and the sword

Taken.
Taken.

> turn the lamp on

The brass lantern is now on.

> roll back the rug and see what's underneath

With a great effort, the rug is moved to one side of the room, revealing the dusty cover of a closed trap door.
You see nothing special about the trap door.

> open the trap door and climb down

The door reluctantly opens to reveal a rickety staircase descending into darkness.
The trap door crashes shut, and you hear someone barring it.

=== Cellar ===

You are in a dark and damp cellar with a narrow passageway leading north, and a crawlway to the south. On the west is the bottom of a steep metal ramp which is unclimbable.

Exits: The Troll Room, East of Chasm, Living Room
Carrying: brown sack, lunch, clove of garlic, glass bottle, quantity of water, brass lantern, sword

> go north


=== The Troll Room ===

This is a small room with passages to the east and south and a forbidding hole leading west. Bloodstains and deep scratches (perhaps made by an axe) mar the walls.

Exits: Cellar, East-West Passage, Maze
You see: troll
Carrying: brown sack, lunch, clove of garlic, glass bottle, quantity of water, brass lantern, sword

> take a look at the troll

A nasty-looking troll, brandishing a bloody axe, blocks all passages out of the room.

> see if the troll will talk to me

The troll isn't much of a conversationalist.

> swing the sword at the troll

The troll takes a heavy blow and staggers, but recovers and resumes his fighting stance.

> keep fighting the troll with the sword

The fatal blow strikes the troll square in the heart: he dies. Almost as soon as the troll breathes his last breath, a cloud of sinister black fog envelops him, and when the fog lifts, the carcass has disappeared. His bloody axe clatters to the floor.

> attack the troll again

The troll is already dead.

> hit him again

The troll is already dead.

> pick up the axe lying there

Taken.

> head east along the passage


=== East-West Passage ===

This is a narrow east-west passageway. There is a narrow stairway leading down at the north end of the room.

Exits: Round Room, The Troll Room, Chasm
Carrying: bloody axe, brown sack, lunch, clove of garlic, glass bottle, quantity of water, brass lantern, sword

> keep going east


=== Round Room ===

This is a circular stone room with passages in all directions. Several of them have unfortunately been blocked by cave-ins.

Exits: Loud Room, East-West Passage, North-South Passage, Narrow Passage, Engravings Cave
Carrying: bloody axe, brown sack, lunch, clove of garlic, glass bottle, quantity of water, brass lantern, sword

> go east some more


=== Loud Room ===

This is a large room with a ceiling which cannot be detected from the ground. There is a narrow passage from east to west and a stone stairway leading upward.

Exits: Damp Cave, Round Room, Deep Canyon
You see: platinum bar
Carrying: bloody axe, brown sack, lunch, clove of garlic, glass bottle, quantity of water, brass lantern, sword

> check out the room we're in


=== Loud Room ===

This is a large room with a ceiling which cannot be detected from the ground. There is a narrow passage from east to west and a stone stairway leading upward.

Exits: Damp Cave, Round Room, Deep Canyon
You see: platinum bar
Carrying: bloody axe, brown sack, lunch, clove of garlic, glass bottle, quantity of water, brass lantern, sword

> go back west to the troll room


=== The Troll Room ===

This is a small room with passages to the east and south and a forbidding hole leading west. Bloodstains and deep scratches (perhaps made by an axe) mar the walls.

Exits: Cellar, East-West Passage, Maze
You see: troll
Carrying: bloody axe, brown sack, lunch, clove of garlic, glass bottle, quantity of water, brass lantern, sword

> head south down to the cellar


=== Cellar ===

You are in a dark and damp cellar with a narrow passageway leading north, and a crawlway to the south. On the west is the bottom of a steep metal ramp which is unclimbable.

Exits: The Troll Room, East of Chasm, Living Room
Carrying: bloody axe, brown sack, lunch, clove of garlic, glass bottle, quantity of water, brass lantern, sword

> crawl through the south crawlway


=== East of Chasm ===

You are on the east edge of a chasm, the bottom of which cannot be seen. A narrow passage goes north, and the path you are on continues to the east.

Exits: Cellar, Gallery
Carrying: bloody axe, brown sack, lunch, clove of garlic, glass bottle, quantity of water, brass lantern, sword

> go east to the gallery


=== Gallery ===

This is an art gallery. Most of the paintings have been stolen by vandals with exceptional taste. The vandals left through either the north or west exits.

Exits: East of Chasm, Studio
You see: painting
Carrying: bloody axe, brown sack, lunch, clove of garlic, glass bottle, quantity of water, brass lantern, sword

> take the painting off the wall

Taken.

> head north into the studio


=== Studio ===

This appears to have been an artist's studio. The walls and floors are splattered with paints of 69 different colors. Strangely enough, nothing of value is hanging here. At the south end of the room is an open door (also covered with paint). A dark and narrow chimney leads up from a fireplace; although you might be able to get up it, it seems unlikely you could get back down.

Exits: Gallery, Kitchen
Carrying: bloody axe, brown sack, lunch, clove of garlic, glass bottle, quantity of water, brass lantern, sword, painting

> look around the studio


=== Studio ===

This appears to have been an artist's studio. The walls and floors are splattered with paints of 69 different colors. Strangely enough, nothing of value is hanging here. At the south end of the room is an open door (also covered with paint). A dark and narrow chimney leads up from a fireplace; although you might be able to get up it, it seems unlikely you could get back down.

Exits: Gallery, Kitchen
Carrying: bloody axe, brown sack, lunch, clove of garlic, glass bottle, quantity of water, brass lantern, sword, painting

> climb up the chimney

You can't get up there with what you're carrying.

> drop the sword and the axe

Dropped.
Dropped.

> drop the sack and the bottle

Dropped.
Dropped.

> try the chimney again


=== Kitchen ===

You are in the kitchen of the white house. A table seems to have been used recently for the preparation of food. A passage leads to the west and a dark staircase can be seen leading upward. A dark chimney leads down and to the east is a small window which is slightly ajar.

Exits: Living Room, Attic, Behind House
Carrying: brass lantern, painting

> climb up the chimney

> go west into the living room


=== Living Room ===

You are in the living room. There is a doorway to the east, a wooden door with strange gothic lettering to the west, which appears to be nailed shut, a trophy case, and a large oriental rug in the center of the room.

Exits: Kitchen, Strange Passage, Cellar
You see: trophy case
Carrying: brass lantern, painting

> open the trophy case and put the painting into it

Opened.
Done.

> open the trap door again and go back down

The door reluctantly opens to reveal a rickety staircase descending into darkness.

=== Cellar ===

You are in a dark and damp cellar with a narrow passageway leading north, and a crawlway to the south. On the west is the bottom of a steep metal ramp which is unclimbable.

Exits: The Troll Room, East of Chasm, Living Room
Carrying: brass lantern

> head back to the troll room


=== The Troll Room ===

This is a small room with passages to the east and south and a forbidding hole leading west. Bloodstains and deep scratches (perhaps made by an axe) mar the walls.

Exits: Cellar, East-West Passage, Maze
You see: troll
Carrying: brass lantern

> head east to the round room


=== East-West Passage ===

This is a narrow east-west passageway. There is a narrow stairway leading down at the north end of the room.

Exits: Round Room, The Troll Room, Chasm
Carrying: brass lantern

> there should be a passage north, take it


=== Chasm ===

A chasm runs southwest to northeast and the path follows it. You are on the south side of the chasm, where a crack opens into a passage.

Exits: Reservoir South, East-West Passage, North-South Passage
Carrying: brass lantern

> follow the passage northeast


=== Reservoir South ===

You are in a long room on the south shore of a large lake, far too deep and wide for crossing.

Exits: Deep Canyon, Chasm, Dam, Stream View, Reservoir
Carrying: brass lantern

> go east to the dam


=== Dam ===

You are standing on the top of the Flood Control Dam #3, which was quite a tourist attraction in times far distant. There is a control panel here, on which a large metal bolt is mounted. Directly above the bolt is a small green plastic bubble.

Exits: Deep Canyon, Dam Lobby, Reservoir South, Dam Base
Carrying: brass lantern

> step north into the dam lobby


=== Dam Lobby ===

This room appears to have been the waiting room for groups touring the dam. There are open doorways here to the north and east marked "Private", and there is a path leading south over the top of the dam.

Exits: Dam, Maintenance Room
You see: matchbook, tour guidebook
Carrying: brass lantern

> pick up the matchbook

Taken.

> see what's in the maintenance room to the north


=== Maintenance Room ===

This is what appears to have been the maintenance room for Flood Control Dam #3. Apparently, this room has been ransacked recently, for most of the valuable equipment is gone. On the wall in front of you is a group of buttons colored blue, yellow, brown, and red. There are doorways to the west and south.

Exits: Dam Lobby
You see: wrench, screwdriver
Carrying: matchbook, brass lantern

> push the yellow button

Click. The green bubble on the dam begins to glow.

> grab the wrench and the screwdriver

Taken.
Taken.

> head back out to the dam lobby and then south onto the dam


=== Dam ===

You are standing on the top of the Flood Control Dam #3, which was quite a tourist attraction in times far distant. There is a control panel here, on which a large metal bolt is mounted. Directly above the bolt is a small green plastic bubble.

Exits: Deep Canyon, Dam Lobby, Reservoir South, Dam Base
Carrying: matchbook, brass lantern, wrench, screwdriver

> turn the bolt with the wrench

The sluice gates open and water pours through the dam. The great reservoir behind it drains away.

> now drop the wrench

Dropped.

> go back south to the deep canyon


=== Deep Canyon ===

You are on the south edge of a deep canyon. Passages lead off in several directions; from far below comes the sound of rushing water.

Exits: Reservoir South, Dam, North-South Passage, Loud Room
Carrying: matchbook, brass lantern, screwdriver

> climb down into the loud room


=== Loud Room ===

This is a large room with a ceiling which cannot be detected from the ground. There is a narrow passage from east to west and a stone stairway leading upward.

Exits: Damp Cave, Round Room, Deep Canyon
You see: platinum bar
Carrying: matchbook, brass lantern, screwdriver

> take the platinum bar

Taken.

> head west to the round room


=== Round Room ===

This is a circular stone room with passages in all directions. Several of them have unfortunately been blocked by cave-ins.

Exits: Loud Room, East-West Passage, North-South Passage, Narrow Passage, Engravings Cave
Carrying: matchbook, brass lantern, screwdriver, platinum bar

> go back up north and out to the dam


=== Dam ===

You are standing on the top of the Flood Control Dam #3, which was quite a tourist attraction in times far distant. There is a control panel here, on which a large metal bolt is mounted. Directly above the bolt is a small green plastic bubble.

Exits: Deep Canyon, Dam Lobby, Reservoir South, Dam Base
You see: wrench
Carrying: matchbook, brass lantern, screwdriver, platinum bar

> walk west across the drained reservoir


=== Reservoir South ===

You are in a long room on the south shore of a large lake, far too deep and wide for crossing.

Exits: Deep Canyon, Chasm, Dam, Stream View, Reservoir
Carrying: matchbook, brass lantern, screwdriver, platinum bar

> look around for anything valuable


=== Reservoir South ===

You are in a long room on the south shore of a large lake, far too deep and wide for crossing.

Exits: Deep Canyon, Chasm, Dam, Stream View, Reservoir
Carrying: matchbook, brass lantern, screwdriver, platinum bar

> take the trunk of jewels


> what am I carrying?

> head back to the dam


=== Dam ===

You are standing on the top of the Flood Control Dam #3, which was quite a tourist attraction in times far distant. There is a control panel here, on which a large metal bolt is mounted. Directly above the bolt is a small green plastic bubble.

Exits: Deep Canyon, Dam Lobby, Reservoir South, Dam Base
You see: wrench
Carrying: matchbook, brass lantern, trunk of jewels, screwdriver, platinum bar

> retrace my steps all the way back to the round room


=== Round Room ===

This is a circular stone room with passages in all directions. Several of them have unfortunately been blocked by cave-ins.

Exits: Loud Room, East-West Passage, North-South Passage, Narrow Passage, Engravings Cave
Carrying: matchbook, brass lantern, trunk of jewels, screwdriver, platinum bar

> now back west to the troll room and down to the cellar


=== Cellar ===

You are in a dark and damp cellar with a narrow passageway leading north, and a crawlway to the south. On the west is the bottom of a steep metal ramp which is unclimbable.

Exits: The Troll Room, East of Chasm, Living Room
Carrying: matchbook, brass lantern, trunk of jewels, screwdriver, platinum bar

> Take me back to the living room


=== Living Room ===

You are in the living room. There is a doorway to the east, a wooden door with strange gothic lettering to the west, which appears to be nailed shut, a trophy case, and a large oriental rug in the center of the room.

Exits: Kitchen, Strange Passage, Cellar
You see: trophy case, painting
Carrying: matchbook, brass lantern, trunk of jewels, screwdriver, platinum bar

> go to the gallery through the crawlway


=== Gallery ===

This is an art gallery. Most of the paintings have been stolen by vandals with exceptional taste. The vandals left through either the north or west exits.

Exits: East of Chasm, Studio
Carrying: matchbook, brass lantern, trunk of jewels, screwdriver, platinum bar

> north to the studio


=== Studio ===

This appears to have been an artist's studio. The walls and floors are splattered with paints of 69 different colors. Strangely enough, nothing of value is hanging here. At the south end of the room is an open door (also covered with paint). A dark and narrow chimney leads up from a fireplace; although you might be able to get up it, it seems unlikely you could get back down.

Exits: Gallery, Kitchen
You see: bloody axe, brown sack, lunch, clove of garlic, glass bottle, quantity of water, sword
Carrying: matchbook, brass lantern, trunk of jewels, screwdriver, platinum bar

> pick up the sword

Taken.

> climb up the chimney

You can't get up there with what you're carrying.

> this chimney won't take it all, so go back south to the gallery


=== Gallery ===

This is an art gallery. Most of the paintings have been stolen by vandals with exceptional taste. The vandals left through either the north or west exits.

Exits: East of Chasm, Studio
Carrying: matchbook, brass lantern, sword, trunk of jewels, screwdriver, platinum bar

> go back out to the cellar


=== Cellar ===

You are in a dark and damp cellar with a narrow passageway leading north, and a crawlway to the south. On the west is the bottom of a steep metal ramp which is unclimbable.

Exits: The Troll Room, East of Chasm, Living Room
Carrying: matchbook, brass lantern, sword, trunk of jewels, screwdriver, platinum bar

> climb up the stairs to the living room


=== Living Room ===

You are in the living room. There is a doorway to the east, a wooden door with strange gothic lettering to the west, which appears to be nailed shut, a trophy case, and a large oriental rug in the center of the room.

Exits: Kitchen, Strange Passage, Cellar
You see: trophy case, painting
Carrying: matchbook, brass lantern, sword, trunk of jewels, screwdriver, platinum bar

> put the trunk of jewels and the platinum bar into the trophy case

Done.
Done.

> look at the trophy case

You see nothing special about the trophy case.

> check my inventory


=== Living Room ===

You are in the living room. There is a doorway to the east, a wooden door with strange gothic lettering to the west, which appears to be nailed shut, a trophy case, and a large oriental rug in the center of the room.

Exits: Kitchen, Strange Passage, Cellar
You see: trophy case, trunk of jewels, platinum bar, painting
Carrying: matchbook, brass lantern, sword, screwdriver

> read the black book

> go east into the kitchen and then upstairs to the attic


=== Attic ===

This is the attic. The only exit is a stairway leading down.

Exits: Kitchen
You see: nasty knife, rope
Carrying: matchbook, brass lantern, sword, screwdriver

> take the rope

Taken.

> what's in here? look around the attic


=== Attic ===

This is the attic. The only exit is a stairway leading down.

Exits: Kitchen
You see: nasty knife
Carrying: matchbook, brass lantern, sword, rope, screwdriver

> go back downstairs to the kitchen


=== Kitchen ===

You are in the kitchen of the white house. A table seems to have been used recently for the preparation of food. A passage leads to the west and a dark staircase can be seen leading upward. A dark chimney leads down and to the east is a small window which is slightly ajar.

Exits: Living Room, Attic, Behind House
Carrying: matchbook, brass lantern, sword, rope, screwdriver

> go west to the living room and then down the trap door to the cellar


=== Cellar ===

You are in a dark and damp cellar with a narrow passageway leading north, and a crawlway to the south. On the west is the bottom of a steep metal ramp which is unclimbable.

Exits: The Troll Room, East of Chasm, Living Room
Carrying: matchbook, brass lantern, sword, rope, screwdriver

> north to the troll room, east to the round room


=== East-West Passage ===

This is a narrow east-west passageway. There is a narrow stairway leading down at the north end of the room.

Exits: Round Room, The Troll Room, Chasm
Carrying: matchbook, brass lantern, sword, rope, screwdriver

> head southeast into the engravings cave


=== Engravings Cave ===

You have entered a low cave with passages leading northwest and east.

Exits: Round Room, Dome Room
Carrying: matchbook, brass lantern, sword, rope, screwdriver

> go east to the dome room


=== Dome Room ===

You are at the periphery of a large dome, which forms the ceiling of another room below you. Protecting you from a precipitous drop is a wooden railing which circles the dome.

Exits: Engravings Cave, Torch Room
Carrying: matchbook, brass lantern, sword, rope, screwdriver

> tie the rope to the railing

The rope drops over the side and comes within ten feet of the floor.

> climb down the rope


=== Torch Room ===

This is a large room with a prominent doorway leading to a down staircase. Above you is a large dome painted with scenes depicting the underground world. In the center of the room sits a white marble pedestal.

Exits: Temple
You see: torch
Carrying: matchbook, brass lantern, sword, rope, screwdriver

> take the torch from the pedestal

Taken.

> go south through the doorway


=== Temple ===

This is the north end of a large temple. On the east wall is an ancient inscription, probably a prayer in a long-forgotten language. Below the prayer is a staircase leading down. The west wall is solid granite. The exit to the north end of the room is through huge marble pillars.

Exits: Egyptian Room, Torch Room, Altar
You see: brass bell
Carrying: matchbook, brass lantern, sword, rope, screwdriver, torch

> look around the temple


=== Temple ===

This is the north end of a large temple. On the east wall is an ancient inscription, probably a prayer in a long-forgotten language. Below the prayer is a staircase leading down. The west wall is solid granite. The exit to the north end of the room is through huge marble pillars.

Exits: Egyptian Room, Torch Room, Altar
You see: brass bell
Carrying: matchbook, brass lantern, sword, rope, screwdriver, torch

> pick up the brass bell

Taken.

> continue on to the altar


=== Altar ===

This is the south end of a large temple. In front of you is what appears to be an altar. In one corner is a small hole in the floor which leads into darkness. You probably could not get back up it.

Exits: Temple, Cave
You see: black book, pair of candles
Carrying: brass bell, matchbook, brass lantern, sword, rope, screwdriver, torch

> take the book and the candles

Taken.
Taken.

> what's written in the black book? read it

Commandment #12592: "Oh ye who go about saying unto each: Hello sailor: Dost thou know the magnitude of thy sin before the gods?"

> squeeze down through the hole in the floor


=== Cave ===

This is a tiny cave with entrances west and north, and a dark, forbidding staircase leading down.

Exits: Mirror Room, Winding Passage, Entrance to Hades
Carrying: brass bell, black book, pair of candles, matchbook, brass lantern, sword, rope, screwdriver, torch

> follow the passage onward


=== Entrance to Hades ===

You are outside a large gateway, on which is inscribed "Abandon every hope all ye who enter here!" The gate is open; through it you can see a desolation, with a pile of mangled bodies in one corner. Thousands of voices, lamenting some hideous fate, can be heard.

Exits: Cave, Land of the Dead
You see: evil spirits
Carrying: brass bell, black book, pair of candles, matchbook, brass lantern, sword, rope, screwdriver, torch

> see what's ahead


=== Entrance to Hades ===

You are outside a large gateway, on which is inscribed "Abandon every hope all ye who enter here!" The gate is open; through it you can see a desolation, with a pile of mangled bodies in one corner. Thousands of voices, lamenting some hideous fate, can be heard.

Exits: Cave, Land of the Dead
You see: evil spirits
Carrying: brass bell, black book, pair of candles, matchbook, brass lantern, sword, rope, screwdriver, torch

> ring the bell

The bell suddenly becomes red hot and falls ringing to the ground. The wraiths, as if paralyzed, stop their jeering and slowly turn to face you. On their ashen faces, the expression of a long-forgotten terror takes shape.

> light the candles with the match

The candles are now lit.

> read the black book aloud

Each word of the prayer reverberates through the hall in a deafening confusion. As the last word fades, a voice, loud and commanding, speaks: "Begone, fiends!" A heart-stopping scream fills the cavern, and the spirits, sensing a greater power, flee through the walls.

> that's a dead end, go back east to the cave


=== Cave ===

This is a tiny cave with entrances west and north, and a dark, forbidding staircase leading down.

Exits: Mirror Room, Winding Passage, Entrance to Hades
Carrying: brass bell, black book, pair of candles, matchbook, brass lantern, sword, rope, screwdriver, torch

> take the dark staircase down


=== Entrance to Hades ===

You are outside a large gateway, on which is inscribed "Abandon every hope all ye who enter here!" The gate is open; through it you can see a desolation, with a pile of mangled bodies in one corner. Thousands of voices, lamenting some hideous fate, can be heard.

Exits: Cave, Land of the Dead
You see: evil spirits
Carrying: brass bell, black book, pair of candles, matchbook, brass lantern, sword, rope, screwdriver, torch

> ring the bell

The bell suddenly becomes red hot and falls ringing to the ground. The wraiths, as if paralyzed, stop their jeering and slowly turn to face you. On their ashen faces, the expression of a long-forgotten terror takes shape.

> read the black book

Each word of the prayer reverberates through the hall in a deafening confusion. As the last word fades, a voice, loud and commanding, speaks: "Begone, fiends!" A heart-stopping scream fills the cavern, and the spirits, sensing a greater power, flee through the walls.

> step into the Land of the Dead and take the skull

Taken.

=== Land of the Dead ===

You have entered the Land of the Living Dead. Thousands of lost souls can be heard weeping and moaning. In the corner are stacked the remains of dozens of previous adventurers less fortunate than yourself. A passage exits to the north.

Exits: Entrance to Hades
Carrying: brass bell, black book, pair of candles, matchbook, crystal skull, brass lantern, sword, rope, screwdriver, torch

> leave the land of the dead and back up to the cave


=== Cave ===

This is a tiny cave with entrances west and north, and a dark, forbidding staircase leading down.

Exits: Mirror Room, Winding Passage, Entrance to Hades
Carrying: brass bell, black book, pair of candles, matchbook, crystal skull, brass lantern, sword, rope, screwdriver, torch

> go north out of the cave


=== Mirror Room ===

You are in a large square room with tall ceilings. On the south wall is an enormous mirror which fills the entire wall. There are exits on the other three walls of the room.

Exits: Winding Passage, Narrow Passage, Cave
Carrying: brass bell, black book, pair of candles, matchbook, crystal skull, brass lantern, sword, rope, screwdriver, torch

> look around


=== Mirror Room ===

You are in a large square room with tall ceilings. On the south wall is an enormous mirror which fills the entire wall. There are exits on the other three walls of the room.

Exits: Winding Passage, Narrow Passage, Cave
Carrying: brass bell, black book, pair of candles, matchbook, crystal skull, brass lantern, sword, rope, screwdriver, torch

> examine the mirror

It's an enormous mirror that fills the entire south wall.

> rub the mirror

There is a rumbling sound and the room shakes; your vision is obscured for a moment. When it clears, you are in a room that looks much the same, but subtly different.

=== Mirror Room ===

You are in a large square room with tall ceilings. On the south wall is an enormous mirror which fills the entire wall. There are exits on the other three walls of the room.

Exits: Cold Passage, Twisting Passage, Cave
Carrying: brass bell, black book, pair of candles, matchbook, crystal skull, brass lantern, sword, rope, screwdriver, torch

> head north out of the mirror room


=== Cold Passage ===

This is a cold and damp corridor where a long east-west passageway turns into a southward path.

Exits: Mirror Room, Slide Room
Carrying: brass bell, black book, pair of candles, matchbook, crystal skull, brass lantern, sword, rope, screwdriver, torch

> keep heading north

> head west along the passage


=== Slide Room ===

This is a small chamber, which appears to have been part of a coal mine. On the south wall of the chamber the letters "Granite Wall" are etched in the rock. To the east is a long passage, and there is a steep metal slide twisting downward. To the north is a small opening.

Exits: Cold Passage, Mine Entrance, Cellar
Carrying: brass bell, black book, pair of candles, matchbook, crystal skull, brass lantern, sword, rope, screwdriver, torch

> keep going west


> check what's here


=== Slide Room ===

This is a small chamber, which appears to have been part of a coal mine. On the south wall of the chamber the letters "Granite Wall" are etched in the rock. To the east is a long passage, and there is a steep metal slide twisting downward. To the north is a small opening.

Exits: Cold Passage, Mine Entrance, Cellar
Carrying: brass bell, black book, pair of candles, matchbook, crystal skull, brass lantern, sword, rope, screwdriver, torch

> slide down the chute


=== Cellar ===

You are in a dark and damp cellar with a narrow passageway leading north, and a crawlway to the south. On the west is the bottom of a steep metal ramp which is unclimbable.

Exits: The Troll Room, East of Chasm, Living Room
Carrying: brass bell, black book, pair of candles, matchbook, crystal skull, brass lantern, sword, rope, screwdriver, torch

> go up to the living room


=== Living Room ===

You are in the living room. There is a doorway to the east, a wooden door with strange gothic lettering to the west, which appears to be nailed shut, a trophy case, and a large oriental rug in the center of the room.

Exits: Kitchen, Strange Passage, Cellar
You see: trophy case, trunk of jewels, platinum bar, painting
Carrying: brass bell, black book, pair of candles, matchbook, crystal skull, brass lantern, sword, rope, screwdriver, torch

> put the skull into the trophy case

Done.

> what's my score?


> turn off the lantern and the torch to save them

The brass lantern is now off.

> go down the trap door into the dark


=== Cellar ===

You are in a dark and damp cellar with a narrow passageway leading north, and a crawlway to the south. On the west is the bottom of a steep metal ramp which is unclimbable.

Exits: The Troll Room, East of Chasm, Living Room
Carrying: brass bell, black book, pair of candles, matchbook, brass lantern, sword, rope, screwdriver, torch

> wander south in the dark


=== East of Chasm ===

You are on the east edge of a chasm, the bottom of which cannot be seen. A narrow passage goes north, and the path you are on continues to the east.

Exits: Cellar, Gallery
Carrying: brass bell, black book, pair of candles, matchbook, brass lantern, sword, rope, screwdriver, torch

> keep going


=== Gallery ===

This is an art gallery. Most of the paintings have been stolen by vandals with exceptional taste. The vandals left through either the north or west exits.

Exits: East of Chasm, Studio
Carrying: brass bell, black book, pair of candles, matchbook, brass lantern, sword, rope, screwdriver, torch
