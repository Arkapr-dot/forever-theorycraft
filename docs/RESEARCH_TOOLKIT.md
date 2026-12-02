# Forever Theorycraft Research Toolkit

The Research Toolkit is a completed optional utility for recording the active class configuration, displayed trees and choice entries on manual request. Captures stay local and talent editing stays in the stock game UI. The packaged addon passed synthetic Lua 5.1 checks. Its live-client compatibility remains unverified. V03-00 and initial engine development can proceed independently of installation or field sessions. [Packaged addon CI](https://github.com/Arkapr-dot/forever-theorycraft/actions/runs/46851312421) · [Roadmap](../ROADMAP.md)

## Install

1. Sign in to GitHub. Open a successful **Research Toolkit addon** run and download **ForeverTheorycraftResearchToolkit.zip** under **Artifacts** on its Summary page. Each artifact is retained for 30 days. [Workflow runs](https://github.com/Arkapr-dot/forever-theorycraft/actions?query=workflow%3A%22Research+Toolkit+addon%22)
2. Close the game. In Battle.net select the **Forever** client and use **Show in Explorer** to locate its game folder. Extract the ZIP **once** into that client's `Interface\AddOns`. Check for `Interface\AddOns\ForeverTheorycraftResearchToolkit\ForeverTheorycraftResearchToolkit.toc` alongside `Talents.lua` and `Commands.lua`.
3. Start Forever, enable **Forever Theorycraft Research Toolkit** in **AddOns**, log into an existing character and open their own active talent window. Type `/ftrt status` to see the saved sample count.

## Smallest useful session

1. On a character you already play, type **`/ftrt BASE`** with the talent window open, before changing anything. Record the sample number, region and realm type. If the hotfix is unknown, record “unknown.” Take one cropped screenshot showing the tabs and spent/free points. No fight, point purchase, reset or new character is needed for this baseline.
2. For the current pack, prefer a level-28 Troll warlock on **1.60.1.71139** if one is available. If an acceptable Affliction/Destruction hybrid is already allocated, recheck it once after a fresh login with **`/ftrt PERSIST`**. Match the configuration, ranks, committed balances and pending state to the baseline. This can document one persisted allocation. If your available character has another class or level, return its single baseline with that scope. Stop there until review identifies a distinction that character can resolve.
3. Log out normally to flush the file. Copy only `WTF\Account\<account>\SavedVariables\ForeverTheorycraftResearchToolkit.lua` from the active game folder into private staging. Review it and the cropped screenshot before sharing. Tell the maintainer which original observations may be retained or redistributed and how to credit them. Keep account folders, names, chat and unrelated addon files private.

For a specific comparison requested after baseline review, use `/ftrt LABEL` with `CAP`, `NO_PRE`, `WITH_PRE`, `LEGAL`, `PERSIST`, `BUDGET`, `TIER`, `MOVE` or `CONTROL`. The chat reply gives the sample number and count of read gaps. Pair the label with what you attempted and what the UI actually did. Reuse earlier controls where possible. [Controlled warlock comparisons](research/V02_TALENT_FIELD_SESSION.md#2-use-one-controlled-set-of-comparisons)

## Read the evidence

The file appends samples under `ForeverTheorycraftResearchDB.samples`. Each sample records its method, label, server timestamp, product/build/interface, locale, client region when available, race, class, level and active configuration IDs. Trees contain the visible edges, gates, conditions, rank/entry data, spell IDs, current queried costs, and separately queried committed and preview balances. A cost belongs to the node at that observed state. `gaps` lists unavailable reads. Missing values stay unknown. A stored zero, false or empty returned list is meaningful.

On the reviewed build, `staged.status` distinguishes `none`, `pending` and `unknown`. The build's API documents a successful no-return for no pending changes. An unavailable or failed call leaves the state unknown. The addon permits a separate `BASE` on another Forever build exposing interface 16001 and records `reviewedBuild = false`. Use that sample only within its actual build. A conflicting active configuration or incompatible client produces a chat message without appending a sample. A character with no readable tree may supply a partial baseline. [Build-specific API evidence](research/V02_TALENT_ACQUISITION.md#the-interface-on-this-build)

Labels describe the player's intention. A preview or disabled button establishes the client's response. A persisted allocation or identifiable server acknowledgment requires the matching context. The v0.9.0 calculator needs admissible rule evidence and six traced allocation outcomes for its first supported hybrid scope. [Talent evidence](research/V02_SOURCE_VALIDATION.md#talent-evidence-and-continuation)

To remove the toolkit, close the game and remove its addon folder. Keep the dedicated SavedVariables file and its backup until the observations have been reviewed.
