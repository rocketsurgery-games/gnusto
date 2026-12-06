# The Lurking Horror on the Rust harness: natural-language playthrough

- Harness: `gnusto games/lurkinghorror --plain --debug` (Rust, `rust-port` 30edef5), model `anthropic/claude-sonnet-5-5` (default).
- Played by agent `play-1` for yak `gnusto-be5e`, in 21 checkpointed segments, using `games/lurkinghorror/walkthrough/summary.txt` as a guide but phrasing every command naturally.
- **129 natural-language commands** (many are `wait`s). Reached walkthrough phase 7 of 15: login and nightmare, the hacker's food-for-key trade, the basement (gloves, crowbar, flask), forklift through dead storage, manhole, cave altar (knife), Great Dome (tentacle climb, bronze plug, note), the floor-waxer corridor and fire axe, the Department of Alchemy, the professor's ritual (cut the pentagram, escape through the trap door), and recovering the ring and the vat. It stopped before the brown building, the hand, the urchin and the lair. Neither win nor death.
- The transcript below is a clean replay of each segment from the checkpoint that the original (debug) session saved. `lurkinghorror-rust-debug.log` is the original session with the parsed actions. The model is stochastic, so the two differ in places (for example, "ask him about my assignment" became `ask-about @odd-paper` in the original session and `ask-about @pc` in the replay).
- Parser summary and failures: see `docs/playthroughs/SUMMARY-gnusto-be5e.md`.

---

You've waited until the last minute again. This time it's the end of the term, so all the TechNet terminals in the dorm are occupied. So, off you go to the old Comp Center. Too bad it's the worst storm of the winter (Murphy's Law, right?), and you practically froze to death slogging over here from the dorm. Not to mention jumping at every shadow, what with all the recent disappearances. Time to find a free machine, get to work, and write that twenty page paper.

=== Terminal Room ===

This is a large room crammed with computer terminals, small computers, and printers. An exit leads south. Banners, posters, and signs festoon the walls. Most of the tables are covered with waste paper, old pizza boxes, and empty Coke cans. There are usually a lot of people here, but tonight it's almost deserted.

Exits: Second Floor
You see: chair, hacker, PC

> look around the room


=== Terminal Room ===

This is a large room crammed with computer terminals, small computers, and printers. An exit leads south. Banners, posters, and signs festoon the walls. Most of the tables are covered with waste paper, old pizza boxes, and empty Coke cans. There are usually a lot of people here, but tonight it's almost deserted.

Exits: Second Floor
You see: chair, hacker, PC

> examine the computer

This is a beyond-state-of-the-art personal computer. It has a 1024 by 1024 pixel color monitor, a mouse, an attached hard disk, and a local area network connection. Fortunately, one of its features is a prominent HELP key. It is currently turned off.

> turn on the computer and log in with the username xyzzy and the password plugh

The computer powers up, goes through a remarkably fast self-check, and greets you, requesting "LOGIN PLEASE:" The only sound you hear is a very low hum.
The computer responds "PASSWORD PLEASE:"
The computer responds "Good evening. You're here awfully late." It displays a list of pending tasks, one of which is in blinking red letters, with large arrows pointing to it. The task reads "Classics Paper," some particularly ominous words next to it say "DUE TOMORROW!" and more reassuringly, a menu box next to that reads "Edit Classics Paper."

> click on the menu box to edit my paper

The menu box is replaced by the YAK text editor and menu boxes listing the titles of your files. The one for your paper is highlighted in a rather urgent-looking shade of red.

> read the strange paper

There's a box for your paper.

> keep reading

You click the box for your paper, and the box grows reassuringly until it fills most of the screen. Unfortunately, the text that fills it bears no resemblance to your paper. The title is the same, but after that, there is something different, very different.

> read on

As you look at it more closely, you find it hard to focus on the screen, but impossible to look away. Your finger strays toward the "MORE" box...

> read the paper on the screen

As you look at it more closely, you find it hard to focus on the screen, but impossible to look away. Your finger strays toward the "MORE" box...

> click on the more box to turn the page

You touch the MORE box, and a new page appears.
The paper appears to be a facsimile overlaid with occasional typescript. The text is mostly in a sort of "Olde English" you've never seen before. What you read is a combination of incomprehensible gibberish, latinate pseudowords, debased Hebrew and Arabic scripts, and an occasional disquieting phrase in English.

> wait and see what happens

The second page is much like the first, but around the edges, not when you look at it straight, it's almost readable. There is something about a "summoning," or a "visitor."

> keep waiting

The third page is in the same script as the first, but laid out like a poem. There are woodcut illustrations which are queasily disturbing.

There is a translation, or notes for one, typed between the lines of the poem:

"He returns, he is called back (?)
The loyal ones (acolytes?) make a sacrifice
Those who survive will meet him (be absorbed? eaten?)
They will live, yet die
Forever will be (is?) nothing to them (to him?)

"His place (lair? burrow?) must be prepared
His food (offerings?) must be prepared
Call him forth (invite him?) with great power
Only an acceptable (tasteful?) sacrifice will call him forth
He will be grateful (satiated?)"

The rest is even more fragmentary.

> keep waiting

The fourth page is a photograph. You try to recoil from the screen, but cannot. Fascinated and repelled at the same time, you wonder: is that a mouth, and what is in it?
You faint, and when you awaken...

=== Place ===

This is a place. Things move about on a broken, rocky surface. Harsh sounds split the air. Something sticky grabs at your feet. There is no color, everything is drained of brightness, dull and lifeless. A path descends into a shallow bowl of black basalt.

Exits: Basalt Bowl

> keep waiting

Time passes.

> look around this strange place


=== Place ===

This is a place. Things move about on a broken, rocky surface. Harsh sounds split the air. Something sticky grabs at your feet. There is no color, everything is drained of brightness, dull and lifeless. A path descends into a shallow bowl of black basalt.

Exits: Basalt Bowl

> pick up the smooth stone


> wait

From below, a low noise begins, and slowly builds. You feel yourself drawn downward by the noise.

=== Basalt Bowl ===

You are at the bottom of a deeply cut, smooth basalt bowl. Dimly seen shapes crowd you on all sides. Ahead, in the focus of the movement, is a rock platform.

Exits: Place, At Platform

> wait a moment

Time passes.

> wait for it to end

The crowd around you begins to sway and groan. They are expecting something. You are drawn forward by the noise.

=== At Platform ===

You stand before a low rock platform, more like an afterthought of piled rocks or a glacial moraine than a work of artifice. You are pushed against the pile by the crowd around you.
You see: smooth stone

> look around


=== At Platform ===

You stand before a low rock platform, more like an afterthought of piled rocks or a glacial moraine than a work of artifice. You are pushed against the pile by the crowd around you.
You see: smooth stone

> grab the smooth stone

You pick up the stone. It feels warm in your hand.
Suddenly, the dimness becomes darkness, and the crowd around you explodes with excitement. You are jostled and shoved from all sides. A low keening begins, building into a deafening, almost mechanical chant. The darkness before you compacts and deepens.

> wait

The darkness before you, now visible, is a creature. It towers over the now-silent crowd. The thing jerks this way and that, spraying a foul ichor. Its palps twitch expectantly, then pound impatiently against the rock. You can feel the smooth stone vibrating in your hand.

> wait

The thing now turns, sensing the presence of the stone. It quests almost blindly for it, then those surrounding you thrust you forward. The thing stoops, its mandibles grasping you. You are lifted towards its gaping maw. The stench and the sounds issuing from it are overwhelming, and you fall unconscious.
You awaken with a start, sitting in a chair in the terminal room. The stone is still clutched in your hand.

=== Terminal Room ===

This is a large room crammed with computer terminals, small computers, and printers. An exit leads south. Banners, posters, and signs festoon the walls. Most of the tables are covered with waste paper, old pizza boxes, and empty Coke cans. There are usually a lot of people here, but tonight it's almost deserted.

Exits: Second Floor
You see: chair, hacker, PC
Carrying: smooth stone, carved symbol

> wait

The hacker wanders over, trying to look nonchalant. "Losing, huh?" he asks wittily. He glances at your terminal, which displays a pattern of snow and unusual characters. He appears somewhat excited.

> look around


=== Terminal Room ===

This is a large room crammed with computer terminals, small computers, and printers. An exit leads south. Banners, posters, and signs festoon the walls. Most of the tables are covered with waste paper, old pizza boxes, and empty Coke cans. There are usually a lot of people here, but tonight it's almost deserted.

Exits: Second Floor
You see: chair, hacker, PC
Carrying: smooth stone, carved symbol

> ask the hacker what's going on with the computer

You should consult the documentation.
He's preoccupied with his own debugging.
asked about program
The hacker, mumbling under his breath, begins a flurry of activity. First the screen returns to something nearly normal, then windows begin popping up like toadstools after a rain.

> ask him about my assignment

You should consult the documentation.
He's preoccupied with his own debugging.
asked about program
The hacker types furiously. After a while he says, "Chomping file system. Your directory has gone seriously west. I fixed it." He checks the screen. "It was mixed up on the file server with some files from the Department of Alchemy." He grunts. "People's names for their nodes are getting weird. This one is called 'Lovecraft.'" He pauses. "Your paper is gone, though. Sorry. Maybe they could help you down there."

> wait for the hacker to say more

The hacker wanders back to his terminal and returns to his hacking.

> head out south and then west to find the kitchen


=== Kitchen ===

This is a filthy kitchen. The exit is to the east. On the wall near a counter are a refrigerator and a microwave.

Exits: Second Floor
You see: package of Funny Bones
Carrying: smooth stone, carved symbol

> open the refrigerator

Opened.

> take the carton of milk? or whatever's in there

Taken.

> open the microwave

The microwave oven is now open.

> put the carton in the microwave and close it

Done.
The microwave oven is now closed.

> set the timer to 300 and start it

The timer display now reads 5:00.
The microwave starts up. The timer begins counting down.

> wait for the food to cook

Time passes.

> wait

Time passes.

> wait

Time passes.

> wait

The microwave stops.

> open the microwave and take out the carton

The microwave oven is now open.
Taken.

> go back east and north to the hacker


=== Terminal Room ===

This is a large room crammed with computer terminals, small computers, and printers. An exit leads south. Banners, posters, and signs festoon the walls. Most of the tables are covered with waste paper, old pizza boxes, and empty Coke cans. There are usually a lot of people here, but tonight it's almost deserted.

Exits: Second Floor
You see: chair, hacker, PC
Carrying: white carton, Chinese food, smooth stone, carved symbol

> ask the hacker about the keys

I've accumulated a few keys over the years. I'm a licensed locksmith, which helps. I can get into any room at Tech.
He pulls the keyring out on its chain, and shows off a key you hadn't noticed before.
This is a master key.
revealed master key

> give the hacker the hot food

Ah! Serious food!
He plunges into the food with all the delicacy and table manners of a shark at a feeding frenzy. Soon a satisfied expression appears on his face.
Now, what was it you were wanting?
gave hot food

> ask the hacker for the master key

Well, I suppose I could loan you the master key for a while. Just don't get into trouble, okay? I'll find you later, when I'm done with all this, and get it back.
He hands you the key.
hacker loaned master key

> give the hacker the carton

Ah! Serious food!
He plunges into the food with all the delicacy and table manners of a shark at a feeding frenzy. Soon a satisfied expression appears on his face.
Now, what was it you were wanting?
gave hot food

> ask the hacker for the master key

Well, I suppose I could loan you the master key for a while. Just don't get into trouble, okay? I'll find you later, when I'm done with all this, and get it back.
He hands you the key.
hacker loaned master key

> look at what I'm carrying

You see nothing special about the master key.
It's a smooth, shiny piece of what might be obsidian. Scratched on it is a symbol.

> leave the terminal room and head downstairs to the basement


=== Basement ===

Bare concrete walls line a wide corridor leading east and west. The elevator is to the south. Stairs lead up. From floor to ceiling run wire channels and steam pipes.

Exits: Computer Center, Temporary Basement, Aero Basement, Elevator
You see: elevator doors
Carrying: master key, smooth stone, carved symbol

> keep going down


> go east into the other basement room


=== Temporary Basement ===

During the Second World War, some temporary buildings were built to house war-related research. Naturally, these buildings, though flimsy and ugly, are still around. This is the basement of one of them. The basement extends west, a stairway leads up, and a large passage is to the east.

Exits: Basement, Dead Storage, Temporary Lab
You see: crowbar, pair of electrician's gloves
Carrying: master key, smooth stone, carved symbol

> pick up the gloves and the crowbar

Taken.
Taken.

> climb up to the lab above


=== Temporary Lab ===

This is a laboratory of some sort. It takes up most of the building on this level, all the interior walls having been knocked down. (One reason these temporary buildings are still here is their flexibility: no one cares if they get more or less destroyed.) A stairway leads down, and a door leads north.

Exits: Temporary Basement, Smith Street
You see: metal flask, cold liquid
Carrying: master key, crowbar, pair of electrician's gloves, smooth stone, carved symbol

> grab the flask

Taken.

> is there anything else interesting here? look around


=== Temporary Lab ===

This is a laboratory of some sort. It takes up most of the building on this level, all the interior walls having been knocked down. (One reason these temporary buildings are still here is their flexibility: no one cares if they get more or less destroyed.) A stairway leads down, and a door leads north.

Exits: Temporary Basement, Smith Street
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, smooth stone, carved symbol

> go back down


=== Temporary Basement ===

During the Second World War, some temporary buildings were built to house war-related research. Naturally, these buildings, though flimsy and ugly, are still around. This is the basement of one of them. The basement extends west, a stairway leads up, and a large passage is to the east.

Exits: Basement, Dead Storage, Temporary Lab
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, smooth stone, carved symbol

> head west and keep going west until I reach the aero basement


=== Aero Basement ===

This basement level room is made of smooth, damp-seeming concrete. Fluorescent lights cast harsh shadows. To the west is a stairway, and to the east the basement area continues.

Exits: Basement, Stairway
You see: forklift
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, smooth stone, carved symbol

> climb into the forklift and start it up

You climb onto the forklift.
The forklift sputters to life.

> drive east, then east again, then east once more


=== Dead Storage ===

This is a storage room. It contains an incredible assemblage of discarded junk. Some of it is so old and mouldering that you can't be sure where one bit of junk stops and the next begins. It's piled to the ceiling on ancient, rotting pallets. you can't even see the east wall.

Exits: Temporary Basement, Ancient Storage
You see: forklift
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, smooth stone, carved symbol

> use the forklift to push the junk out of the way

You have a little trouble using the forklift, but it's not really all that hard. You start clearing junk, moving it around and trying to create a passage.

> shove the junk again

You continue moving junk, becoming more proficient with the forklift.

> and again

You continue moving junk, becoming more proficient with the forklift.

> once more with the forklift

You've built a fairly narrow (about one forklift wide) path through the junk. You can see an opening into a further storage room beyond this one.

> get out of the forklift

You climb off the forklift.

> head east into the storage room beyond


=== Ancient Storage ===

What's deader than dead storage? That's what's in this room. Most of the contents have collapsed or rusted back to the primordial ooze. There is mold growing on some of the unidentifiable piles. Stagnant puddles of water pollute the floor. You can now believe how old some of these foundations are said to be.

Exits: Dead Storage, Brick Tunnel
You see: manhole, manhole cover, manhole cover
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, smooth stone, carved symbol

> pry up the manhole cover with the crowbar

You lever the manhole cover aside, and crusted dirt falls into a dark hole below.

> climb down the manhole

You push your way through cobwebs, damp fungus, and other obstructions.

=== Brick Tunnel ===

This is an ancient tunnel constructed of roughly mortared bricks and stones. The tunnel continues a long way north and south from here.

Exits: Ancient Storage, Renovated Cave, Cinderblock Tunnel
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, smooth stone, carved symbol

> look around the tunnel


=== Brick Tunnel ===

This is an ancient tunnel constructed of roughly mortared bricks and stones. The tunnel continues a long way north and south from here.

Exits: Ancient Storage, Renovated Cave, Cinderblock Tunnel
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, smooth stone, carved symbol

> head north and then down toward the cave


=== Before the Altar ===

You are at the bottom of the cave. The huge slab in the center is a sort of altar. It is carved with strange and disturbing symbols, the largest of which looks very familiar. Some of the symbols are obscured by rusty red stains. Nearby is an iron plate set in the concrete of the floor.

Exits: Renovated Cave
You see: knife
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, smooth stone, carved symbol

> look for anything to take on the altar

The slab is roughly circular, made of indifferently dressed New England granite, and about three feet high. It is carved all over with odd glyphs, symbols, and strange animal (or part-animal?) figures. The top is covered with a brown stain shading to red at the edges.

> take the knife

Taken.

> climb back out of the cave


=== Renovated Cave ===

You are in a huge, cave-like construction. A path leads down to a floor partly covered with rough concrete. The walls and ceiling are high and reinforced with beams of wood, iron, and steel. In the center of the floor you can see a large, flat slab. The only exit is behind you to the south.

Exits: Brick Tunnel, Before the Altar
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, knife, smooth stone, carved symbol

> head south through the tunnel and up through the manhole

You make your way along the long tunnel.

=== Ancient Storage ===

What's deader than dead storage? That's what's in this room. Most of the contents have collapsed or rusted back to the primordial ooze. There is mold growing on some of the unidentifiable piles. Stagnant puddles of water pollute the floor. You can now believe how old some of these foundations are said to be.

Exits: Dead Storage, Brick Tunnel
You see: manhole, manhole cover
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, knife, smooth stone, carved symbol

> walk all the way back west through the storage rooms to the aero basement


=== Aero Basement ===

This basement level room is made of smooth, damp-seeming concrete. Fluorescent lights cast harsh shadows. To the west is a stairway, and to the east the basement area continues.

Exits: Basement, Stairway
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, knife, smooth stone, carved symbol

> take the stairs up to the lobby


=== Aero Lobby ===

This is the lobby of the Aeronautical Engineering Building. Stairs lead down and a corridor heads south towards the main building.

Exits: Infinite Corridor, Stairway
You see: urchin
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, knife, smooth stone, carved symbol

> go south into the long corridor


=== Infinite Corridor ===

The so-called infinite corridor runs from east to west in the main campus building. This is the west end. Side corridors lead north and south, and a set of doors leads west into the howling blizzard.

Exits: Mass. Ave., Aero Lobby, Infinite Corridor, Engineering Building
You see: plastic container
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, knife, smooth stone, carved symbol

> look around the corridor


=== Infinite Corridor ===

The so-called infinite corridor runs from east to west in the main campus building. This is the west end. Side corridors lead north and south, and a set of doors leads west into the howling blizzard.

Exits: Mass. Ave., Aero Lobby, Infinite Corridor, Engineering Building
You see: plastic container
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, knife, smooth stone, carved symbol

> wait for a bit and see what is going on

Time passes.

> keep waiting

Time passes.

> wait some more

Time passes.

> wait

Time passes.

> wait again

Time passes.

> walk east along the corridor two blocks

The floor waxer waxes away to the east.

=== Infinite Corridor ===

The so-called infinite corridor runs from east to west in the main campus building. The corridor extends both ways from here. A stairway leads up, and a door leads out to the Great Court.

Exits: Infinite Corridor, Great Court, Great Dome
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, knife, smooth stone, carved symbol

> go up the stairs to the great dome


=== Great Dome ===

Here a walkway circles the base of a huge ornate dome. Below is the Infinite Corridor. From stories of Tech Exploring trips, you recall that there is supposed to be a ladder here. On the other hand, there is a shiny rope-like thing hanging near where the ladder used to be, and leading upward.

Exits: Infinite Corridor, Top of Dome
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, knife, smooth stone, carved symbol

> put on the electrician's gloves

You put on the gloves. They're a little big, but not really such a bad fit.

> climb the tentacle

You stand up on the catwalk, catching your breath for a moment. Your eyes stray along the strand you climbed. It trails along the catwalk, where it joins something large and squishy squatting at the far side. A single, bright-blue eye opens in the squishy mass, and the tentacle (for that's what it is) retracts. The mass almost flows through the spaces in the catwalk railing and drops to the floor fifteen feet below. Before you can react, it's gone.

=== Top of Dome ===

Inside the great dome, near the top, a metal catwalk is precariously perched. There is no way further up, but a small metal door is set in the side of the dome.

Exits: Roof of Great Dome, Great Dome
You see: wooden ladder
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, knife, smooth stone, carved symbol

> open the dome door

You open the door, and freezing air, blowing snow, and howling wind enter and whip around you.

> step out through the door and climb up onto the roof

You enter the freezing, biting cold of the blizzard.
Bitter, bone-cracking cold assaults you continuously. The temperature and the blizzard conditions are both horrible.
You scramble up the icy surface of the dome, almost slipping a few times, but finally you make it to the top.

=== On the Great Dome ===

This is the very top of the Great Dome, a favorite place for Tech fraternities to install cows, Volkswagen Beetles, giant birthday candles, and other bizarre objects. The top is flat, round, and about five feet in diameter. It's very windy, which has kept the snow from accumulating here. The only way off is down.

Exits: Roof of Great Dome
You see: bronze plug
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, knife, smooth stone, carved symbol

> pry the bronze plug out with the crowbar

You pry the plug out of its socket, revealing a cylindrical hole about the same diameter but somewhat deeper. There is a piece of paper in the hole.

> take the note

Taken.

> climb back down inside

You can feel the cold worming its way through your layers of clothing and biting into your flesh.

=== Top of Dome ===

Inside the great dome, near the top, a metal catwalk is precariously perched. There is no way further up, but a small metal door is set in the side of the dome. Frigid wind and snow blow through the open door.

Exits: Roof of Great Dome, Great Dome
You see: wooden ladder
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, bronze plug, piece of paper, knife, smooth stone, carved symbol

> read the note

You unroll the piece of paper and read the shaky handwriting: "I can no longer face what I've been doing. I can't sleep, I start at the slightest noise, and even dulling my senses with alcohol or drugs is no longer enough. I refuse to participate in what he is doing any more. Either he is insane, or I am insane, or (and this is what I fear most) the universe itself is insane. I have only one final warning: I am the only suicide, but I will not be the final death." The name signed to it is oddly familiar.

> go back down to the corridor


=== Infinite Corridor ===

The so-called infinite corridor runs from east to west in the main campus building. The corridor extends both ways from here. A stairway leads up, and a door leads out to the Great Court.

Exits: Infinite Corridor, Great Court, Great Dome
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, bronze plug, piece of paper, knife, smooth stone, carved symbol

> wait for the floor waxer to go by

Time passes.

> wait

The floor waxer, approaching from the east, is now here.

> wait

Time passes.

> wait

Time passes.

> wait for the waxer to pass

Time passes.

> wait

Time passes.

> wait

The floor waxer waxes away to the west.

> wait

Time passes.

> wait

Time passes.

> head east along the corridor


=== Infinite Corridor ===

The so-called infinite corridor runs from east to west in the main campus building. The corridor extends both ways from here. Many closed and locked offices are to the north and south.

Exits: Infinite Corridor
You see: emergency cabinet, fire axe
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, bronze plug, piece of paper, knife, smooth stone, carved symbol

> smash the glass of the emergency cabinet

Wearing the heavy gloves, you confidently smash the glass with a blow of your hands!

> take the axe

> keep heading east down the corridor


=== Infinite Corridor ===

The so-called infinite corridor runs from east to west in the main campus building. This is the east end. The corridor branches north and south here.

Exits: Infinite Corridor, Fruits and Nuts, Chemistry Building
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, bronze plug, piece of paper, fire axe, knife, smooth stone, carved symbol

> wait for the waxer to pass

Time passes.

> wait

Time passes.

> wait

Time passes.

> wait

Time passes.

> wait

Time passes.

> go east


> go east again


> head south into the chemistry building


=== Chemistry Building ===

This corridor is lined with closed, dark offices. At the south end of the corridor is a door with a light shining behind it. There is something written on the door.

Exits: Infinite Corridor, Department of Alchemy
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, bronze plug, piece of paper, fire axe, knife, smooth stone, carved symbol

> read what is written on the door

Painted on the door, in calligraphy indistinguishable from any other door at Tech, is the phrase "Department of Alchemy." You always used to wonder what was behind that door.

> knock on the door

You knock on the door. The hollow sound reverberates down the hall. You sort of wish you had knocked more softly.

> wait for someone to answer

Time passes.

> go south into the office

The door is locked.
The door opens partway, revealing a professorial man in a white lab coat. He smiles. "Good evening! I don't get many visitors this late. You're not one of my students, are you?" He ushers you into the room without waiting for an answer, closing the door behind you.

=== Department of Alchemy ===

This office is clinically clean, shiny, and modern. It looks like something out of a science fiction movie. A closed door to the north leads back into the corridor and an archway opens to the south.

Exits: Chemistry Building, Lab
You see: sign-up sheet, professor, brass hyrax
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, bronze plug, piece of paper, fire axe, knife, smooth stone, carved symbol

> show the professor the note

He reads it carefully. "What drivel! This just confirms my suspicions. He had clearly gone over the edge. Drug use, drinking, insanity. It's only too bad that I didn't realize what was happening. I might have helped him."
The professor gazes at you with a distinctly predatory air.

> go south through the archway

The professor guides you to the center of the lab, where a strange pentagonal symbol is chalked on the floor. He cuts one of the chalk lines with a small knife you had not previously noticed, pushes you into the center of the chalked symbol, and redraws the line, muttering softly and rhythmically as he does so. "There, that's done. Don't move from there, it'll only make things worse for you." He makes some odd gestures at the archway and then goes over to the lab bench.

=== Lab ===

The lab is an ultramodern, fully equipped chemistry lab. Unfortunately, or perhaps fortunately, you aren't a chemistry major, so the equipment might as well be magical.

Exits: Department of Alchemy, Cinderblock Tunnel
You see: lab bench, vat, tarry liquid, Alchemy Department computer, professor, brass hyrax, piece of paper
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, bronze plug, fire axe, knife, smooth stone, carved symbol

> wait

The professor is preparing something at the lab bench. "Alchemy is my chosen field, and I've gotten ridiculed for it. It's like chemistry, except that chemists don't recognize that some natural laws are enforced by persons, not physics. Some of them will grant power, or knowledge, but they must be placated, or even bribed. They're not of this earth, not demons or devils, and they aren't always friendly. To me it's just an unpleasant necessity on the path to power. When I'm done, they won't laugh anymore!"

> wait

The professor enters another pentagram, and begins a highly choreographed ritual. "This may seem a little silly to you, but the symbology is what's important. Certain alignments, certain aspects. In a few moments, it won't matter anyway," he remarks. "There is very little room for error here, so be calm." He chants, he brandishes strange instruments, moves about inside the pentagram, and occasionally points to you. It becomes clear exactly what he meant by the word "bribe."

> cut the pentagram with the knife

You cut the outer lines of the pentagram. It no longer completely encloses you.
The chant grows more complex, with rhythms and cadences that make you want to stop your ears. The room appears to be getting darker., the professor having difficulty with the almost unpronounceable words

> step out of the pentagram

You push your way through a soft spot just over the scuff marks, and are outside the pentagram. The air is thick and close.
A thick black mist begins to form in the room. Parts are darker, and parts lighter, and the dark parts form a disturbing shape. The professor chants and calls more loudly now, and you realize the calls are being answered.

> push the lab bench aside

It's heavy, but it moves, revealing a hinged metal trapdoor beneath.
The room is now freezing cold, though the windows are shuttered and tightly curtained. Low, bone-rattling vibrations shake the room in cadence with the chant. The black mist is growing thicker. The professor is alternately looking at you and at the mist.

> open the trap door under it

It swings open easily.
The black mist swirls wildly around the room, and a deep bass voice gibbers out of thin air. "No!" screams the professor, and jumps toward you out of his own pentagram. He realizes what he has done, and tries to reenter, but the mist grabs at him.

> go down the trap door

From above, you hear a thunderous noise, a maniacal scream, and then the sound of equipment smashing. Around the trapdoor pours a blinding flash of light. Finally you hear an almost inaudible whimper, then nothing. The light fades.

=== Cinderblock Tunnel ===

This is a tunnel whose walls are cinderblock, with a concrete floor and ceiling. A metal ladder leads up to a closed metal plate in the ceiling, and the tunnel continues north, where the cinderblock walls become brick.

Exits: Brick Tunnel, Lab
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, bronze plug, fire axe, knife, smooth stone, carved symbol

> wait

Time passes.

> wait

Time passes.

> climb back up into the lab

The trapdoor isn't open.
It pushes open easily.

=== Lab ===

It is pitch black.

Exits: Department of Alchemy, Cinderblock Tunnel
You see: lab bench, vat, tarry liquid, Alchemy Department computer, brass hyrax
Carrying: master key, crowbar, pair of electrician's gloves, metal flask, cold liquid, bronze plug, fire axe, knife, smooth stone, carved symbol

> pick up the ring the professor left behind

Taken.

> take the vat of elixir

Taken.
