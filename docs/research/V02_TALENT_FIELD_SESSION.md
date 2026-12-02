# Player field session · Forever talent evidence

**Optional V02-09 research procedure for an existing level-28 Troll warlock on wowf build 71139.** It applies to future v0.9.0 talent evidence when existing captures or established rules leave a specific distinction unresolved. One Affliction/Destruction configuration can serve as the positive control for several cases. The tables give candidate inputs. Record whether each outcome was observed or derived from a cited rule. [Why this scope and these APIs](V02_TALENT_ACQUISITION.md) · [Research character selection](../architecture/MECHANICS_VERIFICATION.md#spend-player-time-on-the-remaining-question)

## 1. Capture the baseline first

1. Open the owner's normal Forever client, log into the character, leave combat and open the default player talent window on the active configuration. Record the UTC date/time, region, realm type and locale. Record a known hotfix identifier if exposed, otherwise enter “unknown.” Crop character/account/realm names and chat from screenshots.
2. Run the following read-only commands in ordinary chat, one line at a time. Take one screenshot of the output and the talent window. Expected build markers are **1.60.1**, **71139**, interface **16001** and Forever project **18**. If the build differs, retain the actual identity and stop this 71139 session. A player on another class/level can submit a separately labeled baseline without spending points.
3. Record the level, class, race, active group/config, the three tab counters, unspent points and any pre-existing pending edits. Preserve the player's original allocation. A capture from the intact baseline is valuable even if respec costs, a locked config or an unavailable test character prevent the experiments.

```lua
/run print("FT09 build",GetBuildInfo())
/run print("project",WOW_PROJECT_ID,WOW_PROJECT_CAMELOT,"locale",GetLocale(),"level",UnitLevel("player")); print("class",UnitClass("player")); print("race",UnitRace("player"))
/run local s=C_SpecializationInfo; local g=s.GetActiveSpecGroup(); print("group",g,"config",s.GetCombatConfigIDForSpecGroup(g),"active",C_ClassTalents.GetActiveConfigID())
```

**Full inventory.** Use the packaged Research Toolkit and type `/ftrt BASE`. Use `/ftrt LABEL` for subsequent comparisons. The toolkit reads the active class trees, including visible edges leading outside the proposed pair, and records the client's own rank, cost and availability data. Pair it with a cropped screenshot for intent, stock UI messages and whether Apply was reached. Screenshots alone work for clearly labeled counters and tooltips, but often omit IDs, amount units and pending ranks. Reuse an eligible inventory for repeated comparisons. [Installation and capture file](../RESEARCH_TOOLKIT.md)

**Without the reader**, use these additional read-only chat commands. The first two set temporary Lua variables in this session to shorten subsequent commands. Choose the root containing the two displayed groups; the candidate class tree is 1116. Stop if a value is nil, the API reports an error, or the open frame and config disagree. A missing value stays unknown.

```lua
/run local s=C_SpecializationInfo; FT09c=s.GetCombatConfigIDForSpecGroup(s.GetActiveSpecGroup()); local v=C_Traits.GetConfigInfo(FT09c); if v then for _,id in ipairs(v.treeIDs) do print("tree",id) end end
/run FT09t=1116; for _,g in ipairs(C_Traits.GetGroupDisplayInfoByTreeID(FT09t)) do print(g.groupID,g.displayName,g.orderIndex) end
/run for _,a in ipairs(C_Traits.GetTreeCurrencyInfo(FT09c,FT09t,true)) do print("committed",a.traitCurrencyID,a.quantity,a.spent,a.maxQuantity,a.spentInTree) end
/run for _,a in ipairs(C_Traits.GetTreeCurrencyInfo(FT09c,FT09t,false)) do print("preview",a.traitCurrencyID,a.quantity,a.spent,a.maxQuantity,a.spentInTree) end
/run FT09n=105913; local n=C_Traits.GetNodeInfo(FT09c,FT09n); if n then print("node",n.ID,n.activeRank,n.currentRank,n.ranksPurchased,n.maxRanks,n.isAvailable,n.meetsEdgeRequirements); print("entry",n.entryIDs[1]) end
/run for _,k in ipairs(C_Traits.GetNodeCost(FT09c,FT09n)) do print("cost",k.ID,k.amount) end
/run local n=C_Traits.GetNodeInfo(FT09c,FT09n); if n and n.entryIDs[1] then print("can purchase",C_Traits.CanPurchaseRank(FT09c,FT09n,n.entryIDs[1])) end
/run local ok,p,r,s=pcall(C_Traits.GetStagedChanges,FT09c); if ok and p and r and s then print("purchases/refunds/swaps",#p,#r,#s) elseif ok and not p and not r and not s then print("no pending edits on 71139") else print("pending state unknown") end
```

`105913` is the proposed Curse of Exhaustion node. Change `FT09n` to an observed node ID for another reading. A missing entry, a false availability flag and a returned zero cost are different results. Photograph the spellbook entry for Shadow Bolt Rank 2, if present, in the same baseline. This addresses the existing pack's separate spell-ownership gap without requiring a cast.

## 2. Use one controlled set of comparisons

All choices and Apply/Cancel actions are manual, in the default UI. Use an already editable test configuration where changes are acceptable. A paid reset, a new character, an extra level or committing a build the player wishes to keep private is unnecessary. Take the baseline and stop if a safe editable configuration is unavailable. Use the normal stock add, refund and undo controls only where offered. Hover the target before each change and include its requirement text in the screenshot. Use preview for negative cases. A greyed control, automatic refund or refused preview edit is recorded exactly as shown. Never force a purchase or submit an invalid packet.

### Candidate ranks for this session

Use the following candidate only if the baseline confirms the nodes, caps, currency and applicable one-point increments. The displayed **Affliction lower ranks** below total 15 under that hypothesis. “Lower” here means rows below the candidate unlock threshold in point progression, visually above Curse of Exhaustion in the frame. The hypothesis comes from the pinned 71139 catalog. [Catalog fields and uncertainties](V02_TALENT_ACQUISITION.md#what-the-actual-warlock-catalog-contains)

| Tab | Node | Candidate rank |
| --- | --- | ---: |
| Affliction | Suppression `105925` | 5 |
| Affliction | Improved Corruption `105924` | 5 |
| Affliction | Improved Life Tap `105921` | 2 |
| Affliction | Grim Reach `105923` | 1 |
| Affliction | Soul Harvest `105922` | 1 |
| Affliction | Amplify Curse `105916` | 1 |
| Affliction, target | Curse of Exhaustion `105913` | 1 |
| Destruction | Improved Shadow Bolt `105889` | 3 |

The **candidate legal total is 19**, with all other purchased ranks zero. Record any granted ranks separately. Keep the third tab in the inventory. Spending there can reduce the same pool; the proposed vectors explicitly leave it empty. If the real level budget, costs, caps, level requirements or exclusivity differ, save the discrepant baseline. Adapt a comparison only when the replacement states still differ in the intended rule alone. A partial return is sufficient where controls cannot be isolated.

| Required case | Manual comparison and evidence to keep | What it can establish |
| --- | --- | --- |
| Rank cap | On the way to the baseline allocation, stop at Suppression 5 with currency still available. Keep the 4→5 delta if seen, the cap, available funds, another affordable button and the ordinary UI response when inspecting/trying the next rank. Tag `CAP`. | Distinguishes a capped node from insufficient funds. Record a hypothetical selection of 6 separately from the retained rank. |
| Missing prerequisite | Stage 15 lower Affliction points with **Amplify 0, Soul Harvest 2**. Keep Improved Shadow Bolt 3 and Curse 0. Read the Curse node, its reason and the currency left (`NO_PRE`). Swap one Soul Harvest point into Amplify, leaving the same lower subtotal, total and free currency. Read the same target (`WITH_PRE`). | Tests the 0/1 boundary for this one-rank predecessor with the tier funded. A later legal commit gives a positive observation for the selected rank. |
| Legal hybrid | From `WITH_PRE`, stage Curse 1. If this is an acceptable build to keep, use the normal Apply action once. Save `LEGAL`. Use a fresh login once for `PERSIST` or retain a clearly identified server acknowledgement for this configuration. Check both tabs, exact ranks, currency and empty pending lists. Reopening the window alone may show cached state. | A persisted configuration is a positive live witness for this character, cost context and build. A preview-only session supplies client evidence. |
| Shared budget exceeded | At the confirmed budget, inspect Improved Shadow Bolt 3→4. It has room under the candidate rank cap. Record its cost, both tab counters, free currency and the stock UI outcome (`BUDGET`). For a positive control if needed, preview removing the Curse leaf and recheck the same Destruction rank with the freed currency. | Tests competition for a shared currency across tabs. Under the candidate costs the attempted total is 20. A disabled button alone does not establish a server rejection. |
| Locked tier | With Amplify 1 retained, reduce **Soul Harvest 1→0**. Set Improved Shadow Bolt 3 and leave Curse unselected. This gives 14 lower Affliction points. Observe the attempt to add Curse with sufficient funds (`TIER`). Reuse `WITH_PRE` at 15 with the same predecessor. | Tests the 14/15 boundary while controlling for the prerequisite and funds. The recorded reason distinguishes a tier gate from an unrelated lock. |
| Fixed-total cross-tree move | Starting from the legal vector, request **Soul Harvest 1→0 and Improved Shadow Bolt 3→4**, retaining Curse 1 and Amplify 1. The requested total stays 19. Capture `MOVE` and the reason, including a refused edit or an automatically removed Curse. If the UI cannot express the whole vector, record the intended before/after vectors and the actual intermediate state. Reuse the `TIER` evidence. | Separates points in Affliction from the same total spent across tabs. Auto-removal is evidence of client enforcement. Never describe the requested invalid vector as a saved build. |

Cases share snapshots. When the original build already supplies the legal witness, reuse it. Do the negative comparisons in preview and discard those drafts before the one persistence check. The order can follow the controls the player actually has. **One screenshot per distinct outcome** is sufficient when a numeric snapshot supplies the state. Preserve the before/after IDs, displayed free/spent amounts and proposed node/rank change. If the stock UI explicitly returns a server response, capture the wording and configuration before/after. An Apply attempt, a generic update notification or a tooltip alone does not identify a server rejection.

## 3. Hand back the smallest reviewable bundle

- **Session record.** Include build, product, interface number, UTC date/time, region/realm type, locale, character race/class/level, active config/group, currency ID, and original or unknown hotfix. Add whether the capture was in a normal, test or preview environment.
- **Evidence per case.** Include label, intended change, previous and proposed vectors, actual retained vector, currency before/after, staged-list state, UI message or observable outcome, capture date and private filename. Mark each as a client query, a stock UI barrier, a persisted accepted state, an explicit server response, or a derived fixture. If one item supports two cases, reference it twice.
- **Rights.** State which original numeric observations and player-authored notes the project may retain and redistribute, and the attribution to apply. Keep raw screenshots and SavedVariables private for review. Share only the dedicated capture, never the account folder, unrelated addon settings, logs, character names or credentials.

A compact private handoff can use one line per outcome, for example:

```text
case | sample numbers / screenshot filenames | proposed change | did Apply reach the server? | actual result / displayed reason
```

Record “unknown” if the stock UI gives no server status. The maintainer can hash the supplied capture files and archive the redacted references during review.

The maintainer checks the complete scoped tree inventories, ranks, costs, required predecessor ranks, effect/ability ownership, all relevant tier and cross-tree rules, exclusions, level budget and six traced expectations before publishing a new immutable pack. A client catalog or read-only capture can supply encoded or displayed facts. A negative fixture may be derived from an independently established applicable rule; it must retain the rule citation and its derived status. Level 28 may leave deeper tiers inaccessible. Their applicability, costs, conditions or exclusions cannot be silently filled from an unrelated character or build. A higher-level observation could resolve a specific unreachable field. An unknown or disputed material rule keeps that scope outside the supported v0.9.0 calculator. V03-00 and initial engine work can proceed without a session. [Talent acceptance criteria](../../ROADMAP.md#v090--talent-calculator--talent-modifiers)
