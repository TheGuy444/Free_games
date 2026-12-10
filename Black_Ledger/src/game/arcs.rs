//! Storyline content. Every arc here is plain data read by the engine in `story.rs`.
//! To add a storyline, add an `Arc` to `ARCS`; the tests check that every node it names exists.

use super::story::{Arc, Choice, Cond, Fx, Next, Node, Rel, Slot, Stat, CHOICE};
use super::Party;
use crate::data::{OVERSIGHT, WIRE};
use Cond::*;
use Fx::*;
use Next::*;
use Rel::*;
use Slot::*;
use Stat::*;

const FRIENDLY_N: Cond = Any(&[Is(N, Ally), Is(N, Friendly)]);

pub const ARCS: &[Arc] = &[
    // ------------------------------------------------------------------ The colonel's coup
    Arc {
        id: "colonel", title: "The colonel's gambit", auto: true, delay: 0,
        start: AtLeast(Turn, 3),
        n: Some(All(&[Unstable(N, 65), Not(&Puppet(N))])),
        m: None, c: None, d: None,
        nodes: &[
            Node { id: "approach", title: "A colonel in {n}", speaker: "Paul Weir", role: "Station Chief", enter: &[],
                body: &[
                    (Is(N, Ally), "\u{201c}Colonel Brask of {n}'s army wants to overthrow {leader}. {leader} is our ally. Brask seems to think we'll look the other way.\u{201d}"),
                    (Is(N, AtWar), "\u{201c}Colonel Brask says he can end the war for us: remove {leader} and sue for peace. He wants Arden's blessing.\u{201d}"),
                    (Is(N, Rival), "\u{201c}Colonel Brask wants to topple {leader}, who has been drifting toward Sovra for years. He asks for our backing.\u{201d}"),
                    (True, "\u{201c}Colonel Brask, a rising officer in {n}, says {leader} is finished and he'd like to be next. He wants to know where Arden stands.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Back him.", fx: &[Set(".backed"), Add(Method, 8)], next: Go("plans", 1), out: "Brask leaves with a phone number and a promise.", ..CHOICE },
                    Choice { label: "String him along and have him tell us everything.", fx: &[Set(".double"), Add(Files, 1)], next: Go("plans", 1), out: "Brask thinks he has a friend. You have a source.", ..CHOICE },
                    Choice { label: "Warn {leader}.", show: Not(&Is(N, AtWar)), fx: &[Set("warned:{n}"), Align(N, 15), Deed(true, "{leader}", "you warned them of a coup", 2)],
                        next: Go("purge", 1), out: "{leader} thanks you personally. Brask has a bad month coming.", ..CHOICE },
                    Choice { label: "Show him the door.", out: "Brask leaves. Somebody else will hear his pitch.", ..CHOICE },
                ] },
            Node { id: "plans", title: "Brask's plan", speaker: "Paul Weir", role: "Station Chief", enter: &[],
                body: &[
                    (Has(".double"), "\u{201c}Brask trusts us completely. He's shown me the whole plan: the barracks, the radio station, the airport. What do you want to do with it?\u{201d}"),
                    (True, "\u{201c}Brask is moving. He wants three things from us: the loyalty files on the officer corps, a promise of recognition, and advice on what to do with {leader}.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Give him the loyalty files on every officer.", show: Has(".backed"), fx: &[Set(".lists"), Add(Method, 5)], next: Go("night", 1), out: "Brask now knows who will fight for {leader} and who won't.", ..CHOICE },
                    Choice { label: "Tell him to keep it bloodless.", show: Has(".backed"), fx: &[Set(".bloodless"), Add(Method, -3)], next: Go("night", 1), out: "Brask promises. You will see.", ..CHOICE },
                    Choice { label: "Tell him {leader} must not survive the night.", show: All(&[Has(".backed"), Any(&[AtLeast(Method, 15), Has("hardliner")])]),
                        fx: &[Set(".kill"), Add(Method, 15)], next: Go("night", 1), out: "Brask doesn't blink. That worries you a little.", ..CHOICE },
                    Choice { label: "Sell the plan to {leader} for a favor.", show: Has(".double"),
                        fx: &[Set("warned:{n}"), Align(N, 20), Add(Files, 1), Deed(false, "Colonel Brask's family", "you sold Brask's coup to {leader}", 1)],
                        next: Go("purge", 1), out: "{leader} gets the plan. You get a friend in {n} and a file.", ..CHOICE },
                    Choice { label: "Let Brask run with it, and watch.", show: Has(".double"), fx: &[Set(".backed")], next: Go("night", 1), out: "You say nothing to anyone. Brask goes ahead.", ..CHOICE },
                ] },
            Node { id: "night", title: "The night of the coup", speaker: "Iris Vance", role: "Head of Security", enter: &[],
                body: &[
                    (Has(".kill"), "\u{201c}Tanks are moving on the palace in {n}. Brask's men have orders about {leader}. This is the last moment to change anything.\u{201d}"),
                    (True, "\u{201c}It's tonight. Tanks are moving on the palace in {n}. Brask is asking for one last thing: our people jamming the loyalist radio net.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Jam the loyalist radio net.", fx: &[Add(Method, 5), Roll(60, &[(Has(".lists"), 20), (Is(N, Rival), 5)], &[Set(".won")], &[Set(".lost")])], next: Branch(&[(Has(".won"), "won")], "lost", 0), ..CHOICE },
                    Choice { label: "Stay out of it and let him try.", fx: &[Roll(45, &[(Has(".lists"), 20)], &[Set(".won")], &[Set(".lost")])], next: Branch(&[(Has(".won"), "won")], "lost", 0), ..CHOICE },
                    Choice { label: "Pull the plug at the last minute.", fx: &[Align(N, 5)], next: End, out: "Brask stands his tanks down. He will never forgive you, and he will never be able to say why.", ..CHOICE },
                ] },
            Node { id: "won", title: "{n} wakes to tanks", speaker: "Colonel Brask", role: "New ruler of {n}",
                enter: &[Set("coup:{n}"), Align(N, 25), Stab(N, -15), Threat(N, -1), Add(Power, 5), News(WIRE, "Military seizes power in {n}", "Colonel Brask promises \u{201c}order, then elections.\u{201d}")],
                body: &[
                    (Has(".kill"), "\u{201c}{leader} is dead. I am told it was quick. Now, Director, what does Arden want from me?\u{201d}"),
                    (True, "\u{201c}{leader} is on a plane into exile. Nobody died who mattered. Now, Director, what does Arden want from me?\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Elections within a year.", fx: &[Set(".elections"), Deed(true, "the people of {n}", "you pushed {n}'s junta toward elections", 1)], next: Go("echo", 3), out: "He agrees, unhappily.", ..CHOICE },
                    Choice { label: "Order first. Rule as long as you need.", fx: &[Set(".junta"), Stab(N, 15), Add(Method, 5)], next: Go("echo", 3), out: "He smiles for the first time.", ..CHOICE },
                    Choice { label: "A base for our ships, signed this week.", fx: &[Set(".base"), Align(N, 10), Add(Safety, 4), Add(Power, 3)], next: Go("echo", 3), out: "The lease is signed before the palace is cleaned.", ..CHOICE },
                ] },
            Node { id: "lost", title: "The coup fails", speaker: "Iris Vance", role: "Head of Security",
                enter: &[Align(N, -20), Stab(N, -10), Threat(N, 1), News(WIRE, "Coup attempt crushed in {n}", "Colonel Brask has been arrested.")],
                body: &[
                    (Has(".backed"), "\u{201c}Loyalist units held the palace. Brask is in a cell, and he has our phone number in his pocket.\u{201d}"),
                    (True, "\u{201c}It's over. Brask failed. Nobody can tie it to us.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Deny everything.", show: Has(".backed"), fx: &[Roll(55, &[], &[Say("{leader} has suspicions and no proof.")], &[Evidence("Colonel Brask's testimony about Arden", 10), Align(N, -15), Say("Brask talks on state television.")])], ..CHOICE },
                    Choice { label: "Trade something for Brask's silence.", show: Has(".backed"), need: AtLeast(Files, 1), fx: &[Add(Files, -1)], out: "A file changes hands. Brask's trial is held in secret.", ..CHOICE },
                    Choice { label: "Move on.", show: Not(&Has(".backed")), ..CHOICE },
                ] },
            Node { id: "purge", title: "{leader} strikes first", speaker: "{leader}", role: "Head of state, {n}",
                enter: &[Set("purge:{n}"), Stab(N, 10), News(WIRE, "{n} arrests 200 officers in coup plot", "{leader} thanks \u{201c}true friends abroad.\u{201d}")],
                body: &[(True, "\u{201c}Brask and two hundred of his friends are in cells. You have my thanks, Director. What can {n} do for Arden?\u{201d}")],
                choices: &[
                    Choice { label: "Ask for a favor to be named later.", fx: &[Add(Files, 1), Add(Power, 3)], next: Go("trials", 3), out: "{leader} writes it down.", ..CHOICE },
                    Choice { label: "Ask that the officers get fair trials.", fx: &[Deed(true, "the families of {n}'s officers", "you asked for fair trials after the purge", 1), Set(".fair")], next: Go("trials", 3), out: "{leader} looks at you oddly, then agrees.", ..CHOICE },
                    Choice { label: "Say nothing.", next: Go("trials", 3), ..CHOICE },
                ] },
            Node { id: "trials", title: "The trials in {n}", speaker: "Jonah Reed", role: "NIA Press Office", enter: &[],
                body: &[
                    (Has(".fair"), "\u{201c}The trials in {n} are almost decent. Brask got twenty years. The Capital Record wants to know who tipped {leader} off.\u{201d}"),
                    (True, "\u{201c}{n} is executing Brask's officers in batches. The Capital Record wants to know who tipped {leader} off.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Take quiet credit.", show: Pres(Party::Unity), fx: &[Add(Favor, 8), Add(Exposure, 4)], out: "The President likes the story.", ..CHOICE },
                    Choice { label: "Say nothing.", fx: &[Add(Exposure, 2)], ..CHOICE },
                    Choice { label: "Brief the committee honestly.", show: Not(&Gutted(OVERSIGHT)), fx: &[Add(Patience, 8), Add(Method, -5)], out: "The committee is grudgingly impressed.", ..CHOICE },
                ] },
            Node { id: "echo", title: "Brask, three months on", speaker: "Paul Weir", role: "Station Chief", enter: &[],
                body: &[
                    (Has(".elections"), "\u{201c}Brask has set an election date. He hates it. The opposition is organizing, and he's asking us whether he should let them.\u{201d}"),
                    (Has(".base"), "\u{201c}Our engineers are pouring concrete at the new base in {n}. Brask wants a second payment, and he's asking politely for now.\u{201d}"),
                    (True, "\u{201c}Brask has banned the opposition paper and closed the universities. He says it's temporary.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Do as the President wants: cut Brask loose.", show: Pres(Party::Civic), fx: &[Add(Favor, 10), Align(N, -20), Unset("coup:{n}")], out: "Brask's calls go unanswered. The Civic White House is pleased.", ..CHOICE },
                    Choice { label: "Keep him close. The President likes strongmen.", show: Pres(Party::Unity), fx: &[Add(Favor, 6), Add(Power, 3), Stab(N, 5)], out: "Brask gets a state visit.", ..CHOICE },
                    Choice { label: "Tell him to let the opposition run.", show: Has(".elections"), fx: &[Deed(true, "{n}'s opposition", "you made Brask keep his promise of elections", 2), Stab(N, -5)], out: "The election is real. Brask may lose it.", ..CHOICE },
                    Choice { label: "Quietly build a file on him.", fx: &[Add(Files, 1), Add(Method, 3)], out: "Every strongman has a weakness. Now you know his.", ..CHOICE },
                ] },
        ],
    },
    // ------------------------------------------------------------------ A border war (port of "Shots at sea")
    Arc {
        id: "border", title: "Shots on the border", auto: true, delay: 0,
        start: AtLeast(Turn, 3),
        n: Some(All(&[Not(&Is(N, Rival)), Not(&Is(N, AtWar))])),
        m: Some(Any(&[Is(M, Rival), Is(M, AtWar)])), c: None, d: None,
        nodes: &[
            Node { id: "shots", title: "Shots on the {n} border", speaker: "{deputy}", role: "Deputy Director", enter: &[],
                body: &[
                    (Is(N, Ally), "\u{201c}A {m} patrol fired on {n} fishermen. Two dead. Our ally {n} wants to know, today, where Arden stands.\u{201d}"),
                    (True, "\u{201c}A {m} patrol fired on {n} fishermen. Two dead. {n} is asking every capital for support, ours included.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Back {n} publicly.", fx: &[Align(N, 10), Align(M, -10), Set(".public")], next: Go("mobilize", 1), out: "The President reads your statement at a press conference.", ..CHOICE },
                    Choice { label: "Run a quiet retaliation against {m}.", fx: &[Add(Method, 10), Add(Safety, 2), Set(".covert"), Deed(false, "{m}'s sailors", "you sank a {m} patrol boat in secret", 1)], next: Go("mobilize", 1), out: "A {m} patrol boat has engine trouble. It does not make it home.", ..CHOICE },
                    Choice { label: "Urge calm on both sides.", fx: &[Align(N, -5), Set(".calm")], next: Go("talks", 2), out: "Calm holds, for now.", ..CHOICE },
                ] },
            Node { id: "mobilize", title: "{m} mobilizes", speaker: "Iris Vance", role: "Head of Security", enter: &[Threat(N, 1)],
                body: &[
                    (Has(".covert"), "\u{201c}{m} found pieces of the patrol boat. They're calling it an act of war, and they're blaming Arden by name. Three divisions are moving toward {n}.\u{201d}"),
                    (True, "\u{201c}{m} is moving three divisions toward the {n} border. This is either a bluff or the start of something.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Send {n} weapons and advisers.", show: FRIENDLY_N, fx: &[Align(N, 15), Set(".armed"), Add(Safety, 2)], next: Go("clash", 1), out: "The first planes land in {n} by morning.", ..CHOICE },
                    Choice { label: "Share satellite intelligence with {n}, nothing more.", fx: &[Align(N, 5), Set(".intel")], next: Go("clash", 1), ..CHOICE },
                    Choice { label: "Offer to mediate.", show: Not(&Has(".covert")), next: Go("talks", 1), out: "Both sides agree to send someone.", ..CHOICE },
                    Choice { label: "Threaten {m} directly.", show: Any(&[Pres(Party::Unity), AtLeast(Power, 40)]), fx: &[Add(Favor, 5),
                        Roll(50, &[(Has(".covert"), -20), (AtLeast(Power, 60), 15)], &[Say("{mleader} blinks. The divisions stop."), Set(".backed_down")], &[Say("{mleader} calls it a declaration of war."), War(M, true)])],
                        next: Branch(&[(Is(M, AtWar), "war"), (Has(".backed_down"), "talks")], "clash", 1), ..CHOICE },
                ] },
            Node { id: "clash", title: "Fighting on the {n} border", speaker: "Iris Vance", role: "Head of Security", enter: &[Stab(N, -10), Stab(M, -5), News(WIRE, "{n} and {m} trade artillery fire", "Villages along the border are emptying.")],
                body: &[
                    (Has(".armed"), "\u{201c}With our weapons, {n} is holding the line. {m} is taking losses and getting angrier with us than with {n}.\u{201d}"),
                    (True, "\u{201c}{n} is losing ground. Refugees are on the roads. {n} is begging for more than satellite photos.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Let them fight it out.", fx: &[Threat(N, 1), Add(Safety, -2)], next: Go("ceasefire", 2), out: "The war burns on without us.", ..CHOICE },
                    Choice { label: "Push both to a ceasefire.", next: Go("talks", 1), ..CHOICE },
                    Choice { label: "Join the fight.", show: FRIENDLY_N, fx: &[War(M, true), Add(Favor, 5)], next: Go("war", 1), out: "The President signs the order.", ..CHOICE },
                ] },
            Node { id: "war", title: "Arden at war with {m}", speaker: "{presname}", role: "President of Arden", enter: &[War(M, true), Add(Approval, 4)],
                body: &[
                    (Pres(Party::Unity), "\u{201c}I told the country tonight that {m} will regret this. Now make sure I wasn't lying, Director.\u{201d}"),
                    (True, "\u{201c}I didn't want this war, Director. Help me end it quickly, and cleanly.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Fight it by the book: intelligence for the military, nothing more.", fx: &[Add(Method, -5), Set(".clean_war")], next: Go("war2", 2), ..CHOICE },
                    Choice { label: "Go after {m}'s leadership.", fx: &[Add(Method, 15), Deed(false, "{m}", "you hunted {m}'s leaders in wartime", 2),
                        Roll(40, &[(AtLeast(Power, 50), 10)], &[Stab(M, -30), Set(".decap"), Say("{m}'s defense minister dies in an air strike.")], &[Scandal("A botched assassination attempt in {m}"), Say("The strike hits the wrong house.")])], next: Go("war2", 2), ..CHOICE },
                    Choice { label: "Sabotage {m}'s supply lines.", fx: &[Add(Safety, 3), Stab(M, -10)], next: Go("war2", 2), out: "Rail bridges in {m} start failing at awkward moments.", ..CHOICE },
                ] },
            Node { id: "war2", title: "The war drags on", speaker: "{deputy}", role: "Deputy Director", enter: &[Add(Safety, -3), Add(Approval, -4)],
                body: &[
                    (Has(".decap"), "\u{201c}{m}'s command is in chaos. Their generals are fighting each other. This is the moment to finish it, or to talk.\u{201d}"),
                    (True, "\u{201c}Two months in and the lines have hardly moved. The papers have started counting coffins.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Seek a ceasefire.", fx: &[War(M, false), Add(Approval, 4)], next: Go("ceasefire", 1), ..CHOICE },
                    Choice { label: "Escalate to win.", fx: &[Add(Power, 4), Add(Favor, 4), Roll(50, &[(Has(".decap"), 25), (Has(".armed"), 10)], &[Set(".victory")], &[Set(".quagmire")])],
                        next: Branch(&[(Has(".victory"), "victory")], "quagmire", 2), ..CHOICE },
                ] },
            Node { id: "victory", title: "{m} sues for peace", speaker: "{presname}", role: "President of Arden", enter: &[War(M, false), Add(Approval, 8), Align(N, 20), Add(Safety, 6)],
                body: &[(True, "\u{201c}{mleader} is asking for terms. The country is cheering. What do we want, Director?\u{201d}")],
                choices: &[
                    Choice { label: "A fair peace.", fx: &[Align(M, 10), Deed(true, "both sides of the {n} border", "you settled for a fair peace", 2)], out: "The treaty is signed in a neutral capital.", ..CHOICE },
                    Choice { label: "Install a friendly government in {m}.", show: Not(&Puppet(M)), fx: &[Plan(M, false)], out: "The planners get to work.", ..CHOICE },
                ] },
            Node { id: "quagmire", title: "No end in sight", speaker: "{chair}", role: "Oversight Committee", enter: &[Add(Approval, -6), Add(Patience, -10)],
                body: &[(True, "\u{201c}Director, the committee wants to know why the NIA promised the President a short war.\u{201d}")],
                choices: &[
                    Choice { label: "Take the blame and push for a ceasefire.", fx: &[War(M, false), Add(Patience, 10), Add(Method, -5)], next: Go("ceasefire", 1), ..CHOICE },
                    Choice { label: "Blame the generals.", fx: &[Add(Favor, -5), Add(Exposure, 4)], next: Go("war2", 2), out: "The generals remember it. The war goes on.", ..CHOICE },
                ] },
            Node { id: "talks", title: "Talks between {n} and {m}", speaker: "{deputy}", role: "Deputy Director", enter: &[],
                body: &[
                    (Has(".covert"), "\u{201c}{m}'s delegation will only sign if Arden admits sinking their boat.\u{201d}"),
                    (True, "\u{201c}Both delegations are in the same hotel. One push from us could decide what kind of deal this is.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Broker a fair deal.", show: Not(&Has(".covert")), fx: &[Align(N, 10), Align(M, 10), Add(Safety, 3), Deed(true, "families on both sides of the {n} border", "you brokered peace between {n} and {m}", 2)], out: "A handshake on the hotel steps. Arden gets the photograph.", ..CHOICE },
                    Choice { label: "Tilt the deal toward {n}.", fx: &[Align(N, 15), Align(M, -15)], out: "{n} gets the islands. {m} gets a grudge.", ..CHOICE },
                    Choice { label: "Admit the sinking, privately.", show: Has(".covert"), fx: &[Align(M, 10), Add(Favor, -8), Add(Method, -5)], out: "{mleader} gets an apology in a sealed envelope. The deal is signed.", ..CHOICE },
                    Choice { label: "Walk away.", show: Has(".covert"), fx: &[Threat(N, 1)], next: Go("clash", 1), ..CHOICE },
                ] },
            Node { id: "ceasefire", title: "An uneasy ceasefire", speaker: "Paul Weir", role: "Station Chief", enter: &[Threat(N, -1), News(WIRE, "Guns fall silent on {n} border", "Monitors report a fragile calm.")],
                body: &[(True, "\u{201c}The guns have stopped on the {n} border. Nobody won. Everybody's counting.\u{201d}")],
                choices: &[Choice { label: "Keep watching.", ..CHOICE }] },
        ],
    },
    // ------------------------------------------------------------------ An asset's family
    Arc {
        id: "family", title: "The engineer's family", auto: true, delay: 0,
        start: AtLeast(Turn, 4),
        n: Some(Any(&[Is(N, Rival), Is(N, AtWar)])),
        m: None, c: None, d: None,
        nodes: &[
            Node { id: "offer", title: "A message from Lira", speaker: "Ana Ruiz", role: "Kestrel team lead", enter: &[],
                body: &[
                    (Has("betrayed_asset"), "\u{201c}An engineer in {n}'s defense ministry, Lira, will give us their new missile plans if we get her family out. She also said this: \u{2018}I know what happened to Voss's people. Prove you're different.\u{2019}\u{201d}"),
                    (True, "\u{201c}An engineer in {n}'s defense ministry, Lira, will give us their new missile plans if we get her husband and two children out.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Family first. Plans after.", fx: &[Set(".family_first")], next: Go("delivery", 1), out: "Lira cries on the line.", ..CHOICE },
                    Choice { label: "Plans first. Then we talk about the family.", fx: &[Set(".plans_first"), Add(Method, 5)], next: Go("delivery", 1), out: "Lira goes quiet, then agrees.", ..CHOICE },
                    Choice { label: "Too risky. Decline.", out: "Lira stops calling.", ..CHOICE },
                ] },
            Node { id: "delivery", title: "Lira delivers", speaker: "Ana Ruiz", role: "Kestrel team lead", enter: &[],
                body: &[
                    (Has(".plans_first"), "\u{201c}She sent half the plans. They're real. She wants her family out before the rest.\u{201d}"),
                    (True, "\u{201c}Her family is in a safe house outside {n}'s capital. Lira stays at her desk until they're out.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Get them out now.", next: Go("extract", 0), ..CHOICE },
                    Choice { label: "Squeeze her for the rest first.", show: Has(".plans_first"), fx: &[Add(Method, 10), Roll(50, &[], &[Add(Files, 1), Add(Safety, 3), Say("The rest of the plans arrive.")], &[Set(".burned")])],
                        next: Branch(&[(Has(".burned"), "caught")], "extract", 1), ..CHOICE },
                ] },
            Node { id: "extract", title: "Extraction from {n}", speaker: "Ana Ruiz", role: "Kestrel team lead", enter: &[],
                body: &[
                    (Is(N, AtWar), "\u{201c}With the war, every road out of {n} has a checkpoint. We'd have to go through the mountains in winter.\u{201d}"),
                    (True, "\u{201c}We can go by road with forged papers, or by sea from the coast. Your call.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "By road, with forged papers.", show: Not(&Is(N, AtWar)), fx: &[Roll(65, &[(Has(".family_first"), 10)], &[Set(".out")], &[Set(".caught")])], next: Branch(&[(Has(".out"), "safe")], "caught", 0), ..CHOICE },
                    Choice { label: "By sea, at night.", fx: &[Roll(55, &[(AtLeast(Power, 40), 10)], &[Set(".out")], &[Set(".caught")])], next: Branch(&[(Has(".out"), "safe")], "caught", 0), ..CHOICE },
                    Choice { label: "Through the mountains.", show: Is(N, AtWar), fx: &[Roll(45, &[], &[Set(".out")], &[Set(".caught")])], next: Branch(&[(Has(".out"), "safe")], "caught", 0), ..CHOICE },
                ] },
            Node { id: "safe", title: "Lira's family is out", speaker: "Ana Ruiz", role: "Kestrel team lead",
                enter: &[Add(Safety, 5), Add(Files, 1), Set("lira_saved"), Deed(true, "Lira and her family", "you got Lira's family out of {n}", 3), Morale(1)],
                body: &[(True, "\u{201c}They're on a plane. Lira walked out of the ministry with the last of the plans in her coat. She asked me to thank you.\u{201d}")],
                choices: &[Choice { label: "Welcome them to Arden.", out: "The teams hear about it. Morale is up.", ..CHOICE }] },
            Node { id: "caught", title: "Lira is arrested", speaker: "Iris Vance", role: "Head of Security",
                enter: &[Align(N, -15), Set("lira_lost"), News(WIRE, "{n} arrests defense engineer for spying", "State television shows her confession.")],
                body: &[(True, "\u{201c}{n}'s security service took Lira at her desk. Her family is still in the safe house, for now.\u{201d}")],
                choices: &[
                    Choice { label: "Trade a prisoner for her family.", fx: &[Align(N, 5), Deed(true, "Lira's children", "you traded for her family after she was caught", 2)], out: "The children cross a bridge at dawn. Lira does not.", ..CHOICE },
                    Choice { label: "Cut ties. Deny she was ours.", fx: &[Add(Method, 8), Deed(false, "Lira's family", "you abandoned Lira after she was caught", 2)], out: "Lira's trial is short.", ..CHOICE },
                ] },
        ],
    },
    // ------------------------------------------------------------------ A foreign election
    Arc {
        id: "vote", title: "The vote in {n}", auto: true, delay: 0,
        start: AtLeast(Turn, 4),
        n: Some(All(&[Not(&Puppet(N)), Not(&Is(N, AtWar))])),
        m: None, c: None, d: None,
        nodes: &[
            Node { id: "campaign", title: "Campaign season in {n}", speaker: "Lena Fischer", role: "Chorus team lead", enter: &[],
                body: &[
                    (Has("rigged:{n}"), "\u{201c}{n} votes in three months. They still remember the last election someone touched, and they suspect it was us.\u{201d}"),
                    (Is(N, Ally), "\u{201c}Our friend {leader} faces a tough reelection against a challenger with Sovran money behind him.\u{201d}"),
                    (Is(N, Rival), "\u{201c}{leader} faces a reformist challenger who actually likes Arden. Sovra is pouring money into the incumbent.\u{201d}"),
                    (True, "\u{201c}{n} votes in three months. The race is close, and both candidates have been asking us for help.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Fund civic groups and monitors.", fx: &[Set(".clean")], next: Go("surprise", 1), out: "Observers start arriving.", ..CHOICE },
                    Choice { label: "Funnel money to our candidate.", fx: &[Set(".money"), Add(Method, 6)], next: Go("surprise", 1), out: "Consultants with Arden accents start appearing in campaign offices.", ..CHOICE },
                    Choice { label: "Stay out of it.", show: Pres(Party::Civic), fx: &[Add(Favor, 5)], out: "The President approves.", ..CHOICE },
                    Choice { label: "Stay out of it.", show: Pres(Party::Unity), fx: &[Add(Favor, -5)], out: "The President wanted a winner.", ..CHOICE },
                ] },
            Node { id: "surprise", title: "An October surprise", speaker: "Lena Fischer", role: "Chorus team lead", enter: &[],
                body: &[(True, "\u{201c}The other side just released tapes of our candidate in {n} taking money. Two weeks to the vote.\u{201d}")],
                choices: &[
                    Choice { label: "Hit back with dirt on their side (1 file).", need: AtLeast(Files, 1), fx: &[Add(Files, -1), Set(".dirt"), Add(Method, 5)], next: Go("night", 1), out: "The tapes have company by morning.", ..CHOICE },
                    Choice { label: "Prove the tapes are fake.", fx: &[Roll(40, &[(Has(".clean"), 15)], &[Set(".debunked"), Say("Our analysts prove the tapes are spliced.")], &[Say("The tapes are real.")])], next: Go("night", 1), ..CHOICE },
                    Choice { label: "Ask {pres} to endorse our candidate.", need: AtLeast(Favor, 50), fx: &[Add(Favor, -5), Set(".endorse")], next: Go("night", 1), ..CHOICE },
                    Choice { label: "Let our candidate weather it.", next: Go("night", 1), ..CHOICE },
                ] },
            Node { id: "night", title: "Election night in {n}", speaker: "Lena Fischer", role: "Chorus team lead",
                enter: &[Roll(45, &[(Has(".money"), 15), (Has(".dirt"), 10), (Has(".debunked"), 15), (Has(".clean"), 5), (All(&[Has(".endorse"), Is(N, Ally)]), 10), (All(&[Has(".endorse"), Is(N, Rival)]), -10), (Has("rigged:{n}"), -10)], &[Set(".won")], &[Set(".lost")])],
                body: &[
                    (Has(".won"), "\u{201c}We won. Narrowly, but we won.\u{201d}"),
                    (True, "\u{201c}We lost. The other side is already celebrating.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Congratulate the winner.", show: Has(".won"), fx: &[Align(N, 15), Add(Power, 3)], out: "{n} has a friendlier government.", ..CHOICE },
                    Choice { label: "Accept the result.", show: Has(".lost"), fx: &[Align(N, -10), Deed(true, "the people of {n}", "you accepted the result of {n}'s election", 1)], out: "Democracy, as they say.", ..CHOICE },
                    Choice { label: "Contest it: plan the winner's removal.", show: All(&[Has(".lost"), Any(&[Pres(Party::Unity), AtLeast(Method, 25)])]), fx: &[Align(N, -10), Plan(N, false)], out: "You open a new file.", ..CHOICE },
                    Choice { label: "Make sure the count goes our way.", show: All(&[Has(".lost"), Has(".money")]), fx: &[Add(Method, 15), Set("rigged:{n}"), Align(N, 10), Evidence("Ballot fraud in {n}", 8), Roll(65, &[], &[Say("The recount finds new ballots.")], &[Scandal("Stealing an election in {n}")])], ..CHOICE },
                ] },
        ],
    },
    // ------------------------------------------------------------------ Our man abroad (port of puppet demands)
    Arc {
        id: "our_man", title: "Our government in {n}", auto: false, delay: 4,
        start: True, n: Some(Puppet(N)), m: None, c: None, d: None,
        nodes: &[
            Node { id: "first", title: "{leader} wants something", speaker: "Paul Weir", role: "Station Chief", enter: &[],
                body: &[
                    (Has("arch:general:{n}"), "\u{201c}{leader} put down protests with live fire. Forty dead. Now he wants more rifles, and he reminds us who put him there.\u{201d}"),
                    (Has("arch:reformer:{n}"), "\u{201c}{leader} has opened an inquiry into how the old government fell. She doesn't know about us. Yet.\u{201d}"),
                    (True, "\u{201c}{leader} wants a monthly payment, or he starts taking calls from the Eastern Directorate.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Send the rifles.", show: Has("arch:general:{n}"), fx: &[Stab(N, 10), Add(Method, 10), Deed(false, "families of protesters in {n}", "you armed the general who shot protesters", 2), Roll(30, &[], &[Scandal("Arming the junta in {n}")], &[])], next: Go("second", 5), out: "The rifles arrive. The streets go quiet.", ..CHOICE },
                    Choice { label: "Tell him to stop, or lose us.", show: Has("arch:general:{n}"), fx: &[Roll(50, &[(AtLeast(Power, 50), 15)], &[Stab(N, -5), Deed(true, "protesters in {n}", "you reined in the general", 1), Say("He grumbles, and the shooting stops.")], &[LosePuppet(N), Set(".gone")])], next: Branch(&[(Has(".gone"), "gone")], "second", 5), ..CHOICE },
                    Choice { label: "Replace him too.", show: Has("arch:general:{n}"), fx: &[LosePuppet(N), Plan(N, false)], out: "Back to the drawing board.", ..CHOICE },
                    Choice { label: "Let the inquiry run.", show: Has("arch:reformer:{n}"), fx: &[Add(Exposure, 6), Deed(true, "{leader}", "you let her inquiry run", 2), Roll(40, &[], &[Leak("how {n}'s old government really fell"), Say("The inquiry finds a payment trail to Arden.")], &[Say("The inquiry blames the old regime.")])], next: Go("second", 5), ..CHOICE },
                    Choice { label: "Remind her who paid for her campaign (1 file).", show: Has("arch:reformer:{n}"), need: AtLeast(Files, 1), fx: &[Add(Files, -1), Add(Method, 10), Roll(30, &[], &[Scandal("Blackmailing {n}'s president")], &[Say("The inquiry is quietly narrowed.")])], next: Go("second", 5), ..CHOICE },
                    Choice { label: "Cut her loose before she finds us.", show: Has("arch:reformer:{n}"), fx: &[LosePuppet(N)], out: "She will not call again.", ..CHOICE },
                    Choice { label: "Pay him from the black budget.", show: Not(&Any(&[Has("arch:general:{n}"), Has("arch:reformer:{n}")])), fx: &[Add(Exposure, 3), Align(N, 5), Set(".paid")], next: Go("second", 5), out: "He takes the money and stays bought.", ..CHOICE },
                    Choice { label: "Squeeze him with his own accounts (1 file).", show: Not(&Any(&[Has("arch:general:{n}"), Has("arch:reformer:{n}")])), need: AtLeast(Files, 1),
                        fx: &[Add(Files, -1), Roll(65, &[], &[Say("He remembers who he works for.")], &[LosePuppet(N), Set(".gone")])], next: Branch(&[(Has(".gone"), "gone")], "second", 5), ..CHOICE },
                    Choice { label: "Let the Directorate have him.", show: Not(&Any(&[Has("arch:general:{n}"), Has("arch:reformer:{n}")])), fx: &[LosePuppet(N)], ..CHOICE },
                ] },
            Node { id: "second", title: "{leader}, a year in", speaker: "Paul Weir", role: "Station Chief", enter: &[],
                body: &[
                    (All(&[Has("arch:general:{n}"), Pres(Party::Civic)]), "\u{201c}{leader} wants to be president for life. {pres} wants him gone by summer.\u{201d}"),
                    (Has("arch:general:{n}"), "\u{201c}{leader} wants to be president for life. A referendum is planned. The result is already printed.\u{201d}"),
                    (Has("arch:reformer:{n}"), "\u{201c}{leader} is popular enough to stand on her own now, and she's asking Arden to close its station in {n}.\u{201d}"),
                    (True, "\u{201c}{leader}'s son was arrested abroad with a suitcase of cash. He wants us to fix it.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Bless the referendum.", show: All(&[Has("arch:general:{n}"), Not(&Pres(Party::Civic))]), fx: &[Stab(N, 10), Add(Power, 4), Add(Method, 5)], out: "He wins with 97 percent.", ..CHOICE },
                    Choice { label: "Do as the President wants: ease him out.", show: All(&[Has("arch:general:{n}"), Pres(Party::Civic)]), fx: &[Add(Favor, 10), LosePuppet(N)], out: "{leader} retires to a villa abroad, furious.", ..CHOICE },
                    Choice { label: "Tell him no, and mean it.", show: Has("arch:general:{n}"), fx: &[Roll(50, &[(AtLeast(Power, 60), 20)], &[Deed(true, "{n}'s opposition", "you stopped {leader} from ruling for life", 2), Say("The referendum is cancelled.")], &[LosePuppet(N)])], ..CHOICE },
                    Choice { label: "Close the station. She has earned it.", show: Has("arch:reformer:{n}"), fx: &[Align(N, 15), Add(Safety, -2), Deed(true, "{leader}", "you respected {n}'s independence", 2)], out: "{n} becomes a real friend, on its own terms.", ..CHOICE },
                    Choice { label: "Keep the station, quietly.", show: Has("arch:reformer:{n}"), fx: &[Add(Method, 5), Roll(60, &[], &[Say("She lets it go.")], &[LosePuppet(N)])], ..CHOICE },
                    Choice { label: "Fix it.", show: Not(&Any(&[Has("arch:general:{n}"), Has("arch:reformer:{n}")])), fx: &[Add(Method, 8), Add(Files, 1), Roll(75, &[], &[], &[Scandal("Freeing {leader}'s son")])], out: "The son flies home. The file stays with you.", ..CHOICE },
                    Choice { label: "Let the courts deal with his son.", show: Not(&Any(&[Has("arch:general:{n}"), Has("arch:reformer:{n}")])), fx: &[LosePuppet(N)], ..CHOICE },
                ] },
            Node { id: "gone", title: "{n} slips away", speaker: "Paul Weir", role: "Station Chief", enter: &[],
                body: &[(True, "\u{201c}{leader} has made his own arrangements. Arden's influence in {n} is over, for now.\u{201d}")],
                choices: &[Choice { label: "Note it.", ..CHOICE }] },
        ],
    },
    // ================================================================== CONGRESS
    // ------------------------------------------------------------------ Oil and water (dirty money, protective or exploitative)
    Arc {
        id: "oil", title: "Oil and water", auto: true, delay: 0,
        start: AtLeast(Turn, 3),
        n: None, m: None, c: Some(All(&[Donor(C, "big oil"), Hiding(C)])), d: None,
        nodes: &[
            Node { id: "spill", title: "A spill in {cstate}", speaker: "Jonah Reed", role: "NIA Press Office", enter: &[],
                body: &[
                    (Dirt(C), "\u{201c}A pipeline burst in {cstate}. The environmental report that should have stopped it was killed last year, and we already know why: {csecret}.\u{201d}"),
                    (True, "\u{201c}A pipeline burst in {cstate}. Wells are black. The environmental report that would have stopped it was killed last year. {c} was the one who killed it.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Find out why {cname} killed it.", show: Not(&Dirt(C)), fx: &[Roll(70, &[(AtLeast(Power, 40), 15)], &[Expose(C), Say("Gauge follows the money to {cdonor}.")], &[Say("The trail goes cold, for now.")])],
                        next: Branch(&[(Dirt(C), "leverage")], "cold", 1), ..CHOICE },
                    Choice { label: "Decide what to do with what we know.", show: Dirt(C), next: Go("leverage", 0), ..CHOICE },
                    Choice { label: "Not our business.", out: "The spill fades from the news. The water does not get cleaner.", ..CHOICE },
                ] },
            Node { id: "cold", title: "The spill, a month on", speaker: "Jonah Reed", role: "NIA Press Office", enter: &[],
                body: &[(True, "\u{201c}A Courier reporter is digging into the {cstate} spill herself. She might get there first.\u{201d}")],
                choices: &[
                    Choice { label: "Help her, quietly.", fx: &[Oust(C, "resigned over oil money behind the {cstate} spill"), Deed(true, "the people of {cstate}", "you helped expose the spill cover-up", 2)], out: "The story runs. {cname} resigns. Cleanup crews arrive.", ..CHOICE },
                    Choice { label: "Warn {cname} she's coming.", fx: &[Sway(C, 30), Owe(C, 1), Deed(false, "the people of {cstate}", "you warned the senator who buried the spill report", 1)], out: "{cname} gets ahead of it. They owe you.", ..CHOICE },
                ] },
            Node { id: "leverage", title: "The {cstate} file", speaker: "Iris Vance", role: "Head of Security", enter: &[],
                body: &[
                    (CaseOpen, "\u{201c}We have {c} cold. And {c} has a vote on the committee that's deciding how hard to look at you.\u{201d}"),
                    (True, "\u{201c}We have {c} cold. The question is what that's worth, and to whom.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Give it to the press. The spill gets cleaned up.", fx: &[Oust(C, "resigned over oil money behind the {cstate} spill"), Add(Exposure, 3), Deed(true, "the people of {cstate}", "you exposed the spill cover-up", 2), Later(0, "Cleanup begins in {cstate}", "The new senator promises a full inquiry.", 2)],
                        out: "{cname} resigns. The pipeline company pays for the cleanup.", ..CHOICE },
                    Choice { label: "Make {cname} stall the inquiry into us.", show: CaseOpen, fx: &[Cool(20), Add(Patience, 10), Sway(C, 40), Owe(C, 1), Set("stalled:{c}"), Add(Method, 10),
                        Deed(false, "the people of {cstate}", "you let the spill cover-up stand to save yourself", 2)], next: Go("seep", 3), out: "{cname} starts asking the committee whether this is really the best use of its time.", ..CHOICE },
                    Choice { label: "Keep it. {cname} works for us now.", show: Not(&CaseOpen), fx: &[Sway(C, 40), Owe(C, 1), Set("stalled:{c}"), Add(Power, 4), Add(Method, 8)], next: Go("seep", 3), out: "{cname} reads the file and asks what you need.", ..CHOICE },
                    Choice { label: "Pass it to {cchallenger}, who is running for the seat.", show: UpSoon(C, 12), fx: &[Back(C), Add(Method, 5)], out: "{cchallenger} starts asking about water quality at every stop.", ..CHOICE },
                ] },
            Node { id: "seep", title: "The spill seeps back", speaker: "Jonah Reed", role: "NIA Press Office", enter: &[News(1, "Children sick near {cstate} spill site", "Parents ask why the report was killed.")],
                body: &[(True, "\u{201c}Kids are sick near the {cstate} spill. The Record is asking who killed the report, and {c} is calling us in a panic.\u{201d}")],
                choices: &[
                    Choice { label: "Protect {cname}: bury the Record's source.", fx: &[Add(Exposure, 5), Sway(C, 15), Add(Method, 10), Roll(65, &[], &[Say("The source recants.")], &[Leak("burying the {cstate} spill"), Say("The source goes to a second paper.")])], out: "", ..CHOICE },
                    Choice { label: "Cut {cname} loose before it reaches us.", fx: &[Oust(C, "resigned as the {cstate} spill scandal grew"), Add(Exposure, 2)], out: "{cname} goes. Nobody asks about the inquiry they stalled. Yet.", ..CHOICE },
                    Choice { label: "Come clean about the report.", fx: &[Oust(C, "resigned over oil money behind the {cstate} spill"), Add(Exposure, 8), Add(Patience, 8), Deed(true, "the people of {cstate}", "you finally exposed the spill cover-up", 1)], out: "It costs you. The cleanup starts.", ..CHOICE },
                ] },
        ],
    },
    // ------------------------------------------------------------------ The chair's crusade (a vote you must flip: a leverage loop)
    Arc {
        id: "crusade", title: "The chair's crusade", auto: true, delay: 0,
        start: Any(&[AtLeast(Exposure, 25), CaseOpen]),
        n: None, m: None, c: Some(All(&[Chair(C), Cold(C, 20)])), d: Some(All(&[Committee(D), Not(&Chair(D)), Cold(D, 50)])),
        nodes: &[
            Node { id: "subpoena", title: "Subpoenas", speaker: "{c}", role: "{crole}", enter: &[],
                body: &[
                    (Has("stalled:{c}"), "\u{201c}I know someone has been leaning on members of my committee, Director. It stops now. Subpoenas go out Monday.\u{201d}"),
                    (True, "\u{201c}The committee is opening a full inquiry into the NIA under your leadership. Subpoenas go out Monday. I'd advise you to cooperate.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Cooperate fully.", fx: &[Sway(C, 20), Add(Method, -8), Add(Exposure, 5), Set(".coop")], next: Go("vote", 2), out: "Boxes of documents go to the Hill. Some of them hurt.", ..CHOICE },
                    Choice { label: "Stall with classification reviews.", fx: &[Sway(C, -10), Add(Method, 5)], next: Go("swing", 1), out: "The documents will arrive, eventually, heavily redacted.", ..CHOICE },
                    Choice { label: "Find out what the chair is hiding.", show: Not(&Dirt(C)), fx: &[Roll(40, &[], &[Expose(C), Say("{c} has a secret after all: {csecret}.")], &[Say("{c} is clean. And now suspicious.")]), Add(Method, 10)], next: Go("swing", 1), ..CHOICE },
                ] },
            Node { id: "swing", title: "The swing vote", speaker: "{deputy}", role: "Deputy Director", enter: &[],
                body: &[
                    (Dirt(D), "\u{201c}The committee votes next month on referring you to the Attorney General. It comes down to {d}, and we know {dname}'s secret: {dsecret}.\u{201d}"),
                    (True, "\u{201c}The committee votes next month on referring you to the Attorney General. It comes down to {d}, from {dstate}. {dname} is undecided.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Court {dname}: a briefing, a favor for {dstate}.", fx: &[Sway(D, 20)], next: Go("vote", 1), out: "{dname} listens politely.", ..CHOICE },
                    Choice { label: "Lean on {dname} with what we know.", show: Dirt(D), fx: &[Sway(D, 60), Owe(D, 1), Add(Method, 10), Set(".leaned")], next: Go("vote", 1), out: "{dname} will be voting no.", ..CHOICE },
                    Choice { label: "Dig into {dname}.", show: Not(&Dirt(D)), fx: &[Roll(50, &[(AtLeast(Power, 40), 10)], &[Expose(D), Sway(D, 50), Owe(D, 1), Set(".leaned"), Say("{dname} has a secret: {dsecret}. {dname} will be voting no.")], &[Sway(D, -15), Say("Nothing, and {dname} noticed.")])], next: Go("vote", 1), ..CHOICE },
                    Choice { label: "Ask {pres} to call {dname}.", show: PresParty(D), need: AtLeast(Favor, 40), fx: &[Add(Favor, -10), Sway(D, 35)], next: Go("vote", 1), out: "The President makes the call.", ..CHOICE },
                    Choice { label: "Get a friend to trade votes with {dname}.", show: Any(&[Owes(C), AtLeast(Power, 50)]), fx: &[Sway(D, 30), Add(Power, -5)], next: Go("vote", 1), out: "A highway in {dstate} gets funded. A vote changes.", ..CHOICE },
                ] },
            Node { id: "vote", title: "The committee votes", speaker: "{c}", role: "{crole}",
                enter: &[Roll(45, &[(Warm(D, 30), 30), (Has(".coop"), 15), (Warm(C, 20), 15), (Cold(D, -20), -15)], &[Set(".spared")], &[Set(".referred")])],
                body: &[
                    (Has(".spared"), "\u{201c}By one vote, the committee declines to refer you to the Attorney General. This isn't over, Director.\u{201d}"),
                    (True, "\u{201c}By one vote, the committee refers you to the Attorney General. I hope you have good lawyers.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Thank them. Graciously.", show: Has(".spared"), fx: &[Add(Patience, 15), Sway(C, 5)], out: "The chair does not shake your hand.", ..CHOICE },
                    Choice { label: "Take the referral like a professional.", show: Has(".referred"), fx: &[Evidence("The Oversight Committee's referral", 15), Add(Patience, 5)], out: "The Attorney General has a fat new folder.", ..CHOICE },
                    Choice { label: "Go after the chair.", show: All(&[Has(".referred"), Dirt(C)]), fx: &[Oust(C, "resigned as chair after a personal scandal"), Evidence("The Oversight Committee's referral", 15), Add(Method, 15), Roll(60, &[], &[], &[Scandal("Taking down the committee chair")])], out: "The chair falls. The referral stands.", ..CHOICE },
                    Choice { label: "Crown a friend as the new chair.", show: All(&[Has(".spared"), Owes(D)]), fx: &[Crown(D), Add(Patience, 10), Add(Power, 5)], out: "{dname} takes the gavel within the month.", ..CHOICE },
                ] },
        ],
    },
    // ------------------------------------------------------------------ A friend under fire (protective)
    Arc {
        id: "smear", title: "A friend under fire", auto: true, delay: 0,
        start: AtLeast(Turn, 4),
        n: None, m: None, c: Some(Warm(C, 25)), d: None,
        nodes: &[
            Node { id: "tape", title: "A tape of {c}", speaker: "Dev Sato", role: "Wire team lead", enter: &[],
                body: &[
                    (UpSoon(C, 6), "\u{201c}A video of {c} taking a bribe is all over the feeds, weeks before {cname}'s election. It's fake. A good fake. Sovran work, from the look of it.\u{201d}"),
                    (True, "\u{201c}A video of {c} taking a bribe is all over the feeds. It's fake. A good fake. Sovran work, from the look of it.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Prove it's fake, publicly.", fx: &[Roll(60, &[], &[Sway(C, 25), Owe(C, 1), Add(Safety, 2), Deed(true, "{c}", "you proved the Sovran tape was fake", 2), Say("Wire's analysis is on every front page. {cname} calls to thank you.")],
                        &[Sway(C, 10), Say("The analysis is solid, but nobody reads analysis.")]), Add(Exposure, 2)], next: Go("after", 2), ..CHOICE },
                    Choice { label: "Hand the proof to {cname} quietly.", fx: &[Sway(C, 15), Owe(C, 1)], next: Go("after", 2), out: "{cname} owes you, and knows it.", ..CHOICE },
                    Choice { label: "Hit back at Sovra the same way.", fx: &[Add(Method, 12), Add(Safety, 1), Sway(C, 10), Roll(70, &[], &[Say("A Sovran minister's own fake tape goes viral.")], &[Scandal("Spreading deepfakes abroad")])], next: Go("after", 2), ..CHOICE },
                    Choice { label: "Let it ride. {cname} will owe more later.", fx: &[Sway(C, -10), Set(".waited")], next: Go("rescue", 1), out: "The tape spreads.", ..CHOICE },
                ] },
            Node { id: "rescue", title: "{c} is drowning", speaker: "{c}", role: "{crole}", enter: &[News(1, "Calls for {c} to resign grow", "The video has been viewed millions of times.")],
                body: &[(True, "\u{201c}Director, I'm finished unless someone with real proof steps in. I'd remember who did. For a very long time.\u{201d}")],
                choices: &[
                    Choice { label: "Step in now.", fx: &[Sway(C, 40), Owe(C, 2), Deed(true, "{c}", "you saved their career from a Sovran fake", 2)], next: Go("after", 2), out: "Your proof lands. {cname} survives, and owes you twice over.", ..CHOICE },
                    Choice { label: "Let {cname} fall.", fx: &[Oust(C, "resigned over a video later shown to be fake"), Add(Safety, -2)], out: "Months later, the tape is proven fake. Too late.", ..CHOICE },
                ] },
            Node { id: "after", title: "{c} remembers", speaker: "{c}", role: "{crole}", enter: &[],
                body: &[
                    (Committee(C), "\u{201c}I sit on the committee that watches you, Director. I'll keep that in mind when it matters.\u{201d}"),
                    (True, "\u{201c}I won't forget this. If you ever need a vote, call me.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Ask for nothing. Yet.", fx: &[Owe(C, 1)], out: "A debt in the bank.", ..CHOICE },
                    Choice { label: "Ask for help with the case against you.", show: CaseOpen, fx: &[Cool(12), Add(Patience, 5)], out: "{cname} makes a few calls to Justice.", ..CHOICE },
                    Choice { label: "Ask for a bigger budget.", fx: &[Add(Budget, 40)], out: "An amendment appears in the appropriations bill.", ..CHOICE },
                ] },
        ],
    },
    // ------------------------------------------------------------------ Votes for the budget (a loop between two members)
    Arc {
        id: "budget_bill", title: "Votes for the NIA budget", auto: true, delay: 0,
        start: AtLeast(Turn, 5),
        n: None, m: None, c: Some(Warm(C, 15)), d: Some(Cold(D, 0)),
        nodes: &[
            Node { id: "ask", title: "{c} has a bill", speaker: "{c}", role: "{crole}", enter: &[],
                body: &[(True, "\u{201c}I can get the NIA a real budget increase through, Director. I'm one vote short, and the vote I need is {d}, who can't stand you.\u{201d}")],
                choices: &[
                    Choice { label: "Let {cname} trade for it: {dname} gets a project in {dstate}.", fx: &[Sway(D, 15), Owe(C, -1), Set(".trade")], next: Go("floor", 1), out: "{cname} spends some of their own favors.", ..CHOICE },
                    Choice { label: "Dig into {dname}.", show: Not(&Dirt(D)), fx: &[Roll(50, &[(AtLeast(Power, 40), 15)], &[Expose(D), Say("{dname}'s secret: {dsecret}.")], &[Say("Nothing yet.")])], next: Branch(&[(Dirt(D), "squeeze")], "floor", 1), ..CHOICE },
                    Choice { label: "Use what we have on {dname}.", show: Dirt(D), next: Go("squeeze", 0), ..CHOICE },
                    Choice { label: "Make the case on the merits.", fx: &[Sway(D, 8), Set(".merits")], next: Go("floor", 1), out: "You testify about what the agency actually does. Some of it.", ..CHOICE },
                ] },
            Node { id: "squeeze", title: "The file on {dname}", speaker: "Iris Vance", role: "Head of Security", enter: &[],
                body: &[(True, "\u{201c}{dname}'s secret: {dsecret}. That's a vote, or a career. Your call.\u{201d}")],
                choices: &[
                    Choice { label: "Use it for the vote.", fx: &[Sway(D, 60), Owe(D, 1), Add(Method, 10), Set(".squeezed")], next: Go("floor", 1), out: "{dname} has a change of heart.", ..CHOICE },
                    Choice { label: "Give it to {dchallenger} instead.", show: UpSoon(D, 12), fx: &[Back(D), Add(Method, 5)], next: Go("floor", 1), out: "The vote may fail, but {dname} may not be back next year.", ..CHOICE },
                    Choice { label: "Hold it for something bigger.", next: Go("floor", 1), ..CHOICE },
                ] },
            Node { id: "floor", title: "The floor vote", speaker: "{c}", role: "{crole}",
                enter: &[Roll(35, &[(Warm(D, 30), 40), (Has(".trade"), 15), (Has(".merits"), 5), (Owes(C), 5)], &[Set(".passed")], &[Set(".failed")])],
                body: &[
                    (Has(".passed"), "\u{201c}It passed. Your budget goes up next month. {dname} voted aye, of all people.\u{201d}"),
                    (True, "\u{201c}One vote short. {dname} held. I'm sorry, Director.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Celebrate quietly.", show: Has(".passed"), fx: &[Add(Budget, 80), Add(Power, 4), Sway(C, 10)], out: "The money arrives.", ..CHOICE },
                    Choice { label: "Remember who voted no.", show: Has(".failed"), fx: &[Sway(D, -10), Set("enemy:{d}")], out: "{dname} goes on a list.", ..CHOICE },
                    Choice { label: "Thank {cname} for trying.", show: Has(".failed"), fx: &[Sway(C, 10)], ..CHOICE },
                ] },
        ],
    },
    // ------------------------------------------------------------------ The primary (support the opponent)
    Arc {
        id: "primary", title: "The challenger calls", auto: true, delay: 0,
        start: True,
        n: None, m: None, c: Some(All(&[Cold(C, -5), UpSoon(C, 10)])), d: None,
        nodes: &[
            Node { id: "call", title: "A call from {cchallenger}", speaker: "{cchallenger}", role: "Candidate for {cstate}", enter: &[],
                body: &[
                    (Committee(C), "\u{201c}I'm running against {c}. You know {cname} has been gunning for your agency on that committee. I could use some help. Research, mostly.\u{201d}"),
                    (True, "\u{201c}I'm running against {c} in {cstate}. I hear you're no fan of {cname}. I could use some help.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Give {cchallenger} what we have on {cname}.", show: Dirt(C), fx: &[Back(C), Add(Method, 10), Set(".dirt")], next: Go("trail", 2), out: "{cchallenger} has an October surprise now.", ..CHOICE },
                    Choice { label: "Help quietly: money and polling, through cutouts.", fx: &[Back(C), Add(Method, 5)], next: Go("trail", 2), out: "Help arrives through three cutouts.", ..CHOICE },
                    Choice { label: "Warn {cname} about the call instead.", fx: &[Sway(C, 30), Owe(C, 1), Deed(true, "{c}", "you warned them about a challenger asking for spy help", 1)], out: "{cname} is stunned, and grateful.", ..CHOICE },
                    Choice { label: "Stay out of elections.", fx: &[Add(Method, -3)], out: "{cchallenger} hangs up, disappointed.", ..CHOICE },
                ] },
            Node { id: "trail", title: "On the campaign trail", speaker: "Jonah Reed", role: "NIA Press Office", enter: &[],
                body: &[
                    (Has(".dirt"), "\u{201c}{cchallenger} used the file in the debate. {c} is reeling, and asking who leaked it.\u{201d}"),
                    (True, "\u{201c}{cchallenger} is closing the gap with {c}. Now there's a problem: {cchallenger} has a skeleton of their own, and {cname}'s people found it.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Bury {cchallenger}'s skeleton.", show: Not(&Has(".dirt")), fx: &[Add(Method, 8), Roll(70, &[], &[Say("The story never runs.")], &[Leak("protecting a congressional candidate"), Say("The story runs anyway, with a new angle: you.")])], ..CHOICE },
                    Choice { label: "Let the campaign sort it out.", show: Not(&Has(".dirt")), ..CHOICE },
                    Choice { label: "Finish {cname}: leak the rest.", show: Has(".dirt"), fx: &[Oust(C, "drops out of the race amid scandal"), Add(Method, 8), Roll(75, &[], &[], &[Scandal("Leaking secrets to sink {c}")])], out: "{cname} withdraws.", ..CHOICE },
                    Choice { label: "Lie low until election day.", show: Has(".dirt"), out: "The voters will finish it.", ..CHOICE },
                ] },
        ],
    },
    // ------------------------------------------------------------------ The whistleblower's senator
    Arc {
        id: "whistle_hill", title: "A whistleblower on the Hill", auto: true, delay: 0,
        start: Any(&[AtLeast(Method, 15), CaseOpen]),
        n: None, m: None, c: Some(All(&[Committee(C), Cold(C, 30)])), d: None,
        nodes: &[
            Node { id: "meeting", title: "{c} has a visitor", speaker: "Iris Vance", role: "Head of Security", enter: &[],
                body: &[
                    (Has("betrayed_asset"), "\u{201c}One of our analysts met {c} last night. She's talking about the asset we traded away. She has documents.\u{201d}"),
                    (True, "\u{201c}One of our analysts met {c} last night, off the books. She brought documents about our operations. {cname} took them.\u{201d}"),
                ],
                choices: &[
                    Choice { label: "Let it go through proper channels.", fx: &[Evidence("An analyst's testimony to {c}", 10), Add(Patience, 10), Sway(C, 20), Add(Method, -8), Deed(true, "the analyst", "you let her take her complaint to Congress", 2)], out: "{cname} files it with the committee. It's legal, and it hurts.", ..CHOICE },
                    Choice { label: "Give {cname} a classified briefing that buries it.", fx: &[Sway(C, 10), Add(Method, 8), Roll(55, &[(Warm(C, 0), 20)], &[Say("{cname} decides the documents lack context.")], &[Evidence("An analyst's testimony to {c}", 12), Say("{cname} sees through it.")])], ..CHOICE },
                    Choice { label: "Remind {cname} what we know about them.", show: Dirt(C), fx: &[Sway(C, 40), Owe(C, 1), Add(Method, 12), Roll(80, &[], &[Say("The documents go back in a drawer.")], &[Scandal("Blackmailing {c} over a whistleblower")])], ..CHOICE },
                    Choice { label: "Discredit the analyst.", fx: &[Add(Method, 12), Deed(false, "the analyst", "you destroyed her for talking to Congress", 2), Roll(60, &[], &[Say("Her clearance is pulled. Nobody believes her.")], &[Leak("retaliation against a whistleblower")])], next: Go("aftermath", 3), ..CHOICE },
                ] },
            Node { id: "aftermath", title: "The analyst, three months on", speaker: "Jonah Reed", role: "NIA Press Office", enter: &[],
                body: &[(True, "\u{201c}The analyst you discredited just signed a book deal. {c} wrote the foreword.\u{201d}")],
                choices: &[
                    Choice { label: "Let the book come out.", fx: &[Add(Exposure, 8), Sway(C, -10)], out: "It sells well.", ..CHOICE },
                    Choice { label: "Classify the manuscript.", fx: &[Add(Method, 8), Roll(60, &[], &[Say("The publisher backs down.")], &[Scandal("Censoring a whistleblower's book")])], ..CHOICE },
                ] },
        ],
    },
    // ------------------------------------------------------------------ The contractor's friend
    Arc {
        id: "contract", title: "A contract for a friend", auto: true, delay: 0,
        start: AtLeast(Turn, 3),
        n: None, m: None, c: Some(Donor(C, "defense contractors")), d: None,
        nodes: &[
            Node { id: "ask", title: "{c} has a donor", speaker: "{c}", role: "{crole}", enter: &[],
                body: &[(True, "\u{201c}Director, there's a firm in {cstate} that builds excellent surveillance gear. Your next contract would be in very good hands with them. I'd consider it a personal favor.\u{201d}")],
                choices: &[
                    Choice { label: "Steer the contract.", fx: &[Sway(C, 30), Owe(C, 1), Set(".steered"), Evidence("A no-bid contract for a donor of {c}", 6)], next: Go("delivery", 3), out: "The contract goes to {cstate}.", ..CHOICE },
                    Choice { label: "Steer it, and keep the receipts.", fx: &[Sway(C, 30), Owe(C, 1), Expose(C), Set(".steered"), Add(Method, 8)], next: Go("delivery", 3), out: "The contract goes to {cstate}. The paper trail goes into your safe.", ..CHOICE },
                    Choice { label: "Refuse politely.", fx: &[Sway(C, -15)], out: "{cname} is all smiles and no warmth.", ..CHOICE },
                    Choice { label: "Refuse, and report it to the Inspector General.", fx: &[Sway(C, -40), Add(Patience, 6), Deed(true, "the Inspector General's office", "you reported a senator's pressure on a contract", 2)], out: "The Inspector General opens a file on {cname}.", ..CHOICE },
                ] },
            Node { id: "delivery", title: "The gear from {cstate}", speaker: "Dev Sato", role: "Wire team lead", enter: &[],
                body: &[(True, "\u{201c}The gear from {cname}'s friends is junk. Half of it doesn't work, and the other half phones home to a server we can't identify.\u{201d}")],
                choices: &[
                    Choice { label: "Quietly replace it and say nothing.", fx: &[Add(Budget, -30)], out: "Expensive silence.", ..CHOICE },
                    Choice { label: "Tell {cname} to make the firm fix it.", fx: &[Sway(C, -5)], out: "The firm sends a technician. And an invoice.", ..CHOICE },
                    Choice { label: "Trace the server.", fx: &[Roll(55, &[], &[Add(Safety, 4), Add(Files, 1), Say("It leads to a Sovran front company. {cname} goes very pale when told.")], &[Say("The trail ends at a data center in Corvel.")])], ..CHOICE },
                ] },
        ],
    },
];
