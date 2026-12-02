# Optional one-session talent reader

The installable **Forever Theorycraft Research Toolkit** implements this FT09Read recipe for manual cross-class collection. Use `/ftrt BASE` with the packaged addon. It also distinguishes the documented no-pending return on 71139 from a failed read. The prototype below uses its own command and SavedVariables file. [Download and installation instructions](../RESEARCH_TOOLKIT.md)

The stock UI and manual queries in the [field session](V02_TALENT_FIELD_SESSION.md) work without an addon. This original, temporary reader reduces transcription when the owner wants a complete numeric inventory. It writes one local SavedVariables entry per manual command. It has no event hooks, timer, network calls, gameplay actions or connection to Forever Theorycraft. It is a research recipe for build 71139. The Lua API names were checked against this build. Actual game capture still requires a player.

## Set up and remove

1. Close the game or log out after protecting any existing draft. In Battle.net, open the active **Forever** installation folder. Locate that client's `Interface/AddOns` and create an `FT09Read` directory. Put the following two plain-text files there. Both filenames must match exactly.
2. Start the matching client and enable **FT09 research capture** for the session. In the player's own active talent window, type `/ft09 BASE`. The chat response gives a sample number or an unavailable reason. Capture further labels only at the boundaries in the field session.
3. Save any intended ordinary game edits separately. A normal logout flushes the dedicated file under the active game's `WTF/Account/<account>/SavedVariables/FT09Read.lua`. Copy only this one file to private evidence staging. The recorded tag is the player's label; review the actual stage lists and observations before interpreting it.
4. With the game closed, remove the temporary `FT09Read` addon directory and, after preserving the evidence, its dedicated SavedVariables file and backup if present. No permanent companion component is installed by the project.

### FT09Read.toc

```text
## Interface: 16001
## Title: FT09 research capture
## SavedVariables: FT09Evidence
FT09Read.lua
```

### FT09Read.lua

```lua
local labels = {
    BASE=true, CAP=true, NO_PRE=true, WITH_PRE=true, LEGAL=true,
    PERSIST=true, BUDGET=true, TIER=true, MOVE=true, CONTROL=true,
}

-- Select numeric fields and flags; omit absent fields. Never serialize general API objects.
local function fields(row, names)
    if type(row) ~= "table" then return nil end
    local out = {}
    for key in names:gmatch("%S+") do
        local v = row[key]
        if type(v) == "number" or type(v) == "boolean" then out[key] = v end
    end
    return out
end

local function rows(list, names)
    if type(list) ~= "table" then return nil end
    local out = {}
    for i, row in ipairs(list) do out[i] = fields(row, names) end
    return out
end

local function snapshot(tag)
    local version, build, buildDate, interface = GetBuildInfo()
    if version ~= "1.60.1" or tostring(build) ~= "71139" or interface ~= 16001
        or WOW_PROJECT_ID ~= 18 or WOW_PROJECT_ID ~= WOW_PROJECT_CAMELOT then
        return nil, "Different product, build or interface."
    end

    local _, race, raceID = UnitRace("player")
    local _, class, classID = UnitClass("player")
    local level = UnitLevel("player")
    if not race or not class or not level or level < 1 then return nil, "Player identity unavailable." end
    local sample = {
        tag=tag, utcEpoch=GetServerTime(), locale=GetLocale(), project=WOW_PROJECT_ID,
        version=version, build=tostring(build), buildDate=buildDate, interface=interface,
        race=race, raceID=raceID, class=class, classID=classID, level=level,
        trees={}, conditions={}, gaps={},
    }
    local function read(at, fn, ...)
        local status
        if type(fn) ~= "function" then status = "function unavailable"
        else
            local ok, a, b, c = pcall(fn, ...)
            if ok and a ~= nil then return a, b, c end
            status = ok and "no result" or "unreadable"
        end
        sample.gaps[#sample.gaps+1] = {at=at, status=status}
        return nil
    end

    local S, T = C_SpecializationInfo or {}, C_Traits or {}
    sample.group = read("active group", S.GetActiveSpecGroup)
    if sample.group then
        sample.groupConfig = read("group config", S.GetCombatConfigIDForSpecGroup, sample.group)
    end
    sample.activeConfig = read("active config", (C_ClassTalents or {}).GetActiveConfigID)
    if sample.groupConfig and sample.activeConfig and sample.groupConfig ~= sample.activeConfig then
        return nil, "Config IDs differ. Reopen the active player tab or record both IDs manually."
    end
    local cfg = sample.groupConfig or sample.activeConfig
    if not cfg then return nil, "No active configuration." end
    local info = read("config info", T.GetConfigInfo, cfg)
    if not info or not info.treeIDs or #info.treeIDs == 0 then return nil, "No loaded class tree." end
    sample.config = cfg
    sample.purchases, sample.refunds, sample.swaps = read("staged changes", T.GetStagedChanges, cfg)

    local currencyFields = "traitCurrencyID quantity maxQuantity spent spentInTree"
    local function condition(id)
        if id and not sample.conditions[id] then
            local c = read("condition " .. id, T.GetConditionInfo, cfg, id)
            sample.conditions[id] = fields(c, "condID type isAlwaysMet isMet isGate isSufficient ranksGranted playerLevel traitCurrencyID spentAmountRequired questID achievementID specSetID traitCondAccountElementID")
        end
    end

    for _, treeID in ipairs(info.treeIDs) do
        local key = "tree " .. treeID
        local tree = {id=treeID, nodes={}}
        sample.trees[#sample.trees+1] = tree
        tree.hash = read(key .. " hash", T.GetTreeHash, treeID)
        local ti = read(key .. " info", T.GetTreeInfo, cfg, treeID)
        if ti then
            tree.flags = fields(ti, "ID cannotRefund rootNodeID")
            tree.gates = rows(ti.gates, "topLeftNodeID conditionID")
            for _, gate in ipairs(tree.gates or {}) do condition(gate.conditionID) end
        end
        tree.committedCurrency = rows(read(key .. " committed", T.GetTreeCurrencyInfo, cfg, treeID, true), currencyFields)
        tree.previewCurrency = rows(read(key .. " preview", T.GetTreeCurrencyInfo, cfg, treeID, false), currencyFields)
        local display = read(key .. " display groups", T.GetGroupDisplayInfoByTreeID, treeID)
        tree.displayGroups = rows(display, "groupID treeID orderIndex skillLineID")
        if display then
            local ids = {}
            for _, g in ipairs(display) do ids[#ids+1] = g.groupID end
            local groups = read(key .. " group balances", T.GetGroupCurrencyInfo, cfg, ids)
            if groups then
                tree.groupCurrency = {}
                for _, g in ipairs(groups) do
                    tree.groupCurrency[#tree.groupCurrency+1] = {
                        groupID=g.traitNodeGroupID, currencies=rows(g.currencyInfos, currencyFields),
                    }
                end
            end
        end

        tree.nodeIDs = read(key .. " nodes", T.GetTreeNodes, treeID)
        for _, id in ipairs(tree.nodeIDs or {}) do
            local loc = "node " .. id
            local v = read(loc, T.GetNodeInfo, cfg, id)
            if v then
                local n = fields(v, "ID posX posY type flags ranksPurchased ranksIncreased activeRank currentRank maxRanks totalMaxRanks canPurchaseRank canRefundRank isAvailable isVisible isDisplayError meetsEdgeRequirements")
                tree.nodes[id] = n
                n.groupIDs, n.entryIDs, n.conditionIDs = v.groupIDs, v.entryIDs, v.conditionIDs
                n.committedEntryIDs = v.entryIDsWithCommittedRanks
                n.activeEntry = fields(v.activeEntry, "entryID rank")
                n.edges = rows(v.visibleEdges, "targetNode type isActive visualStyle")
                n.costs = rows(read(loc .. " cost", T.GetNodeCost, cfg, id), "ID amount")
                for _, c in ipairs(v.conditionIDs or {}) do condition(c) end
                n.entries = {}
                for _, entryID in ipairs(v.entryIDs or {}) do
                    local ekey = "entry " .. entryID
                    local e = read(ekey, T.GetEntryInfo, cfg, entryID)
                    if e then
                        local entry = fields(e, "definitionID type maxRanks isAvailable isDisplayError")
                        n.entries[entryID] = entry
                        entry.conditionIDs = e.conditionIDs
                        for _, c in ipairs(e.conditionIDs or {}) do condition(c) end
                        if e.definitionID then
                            local def = read(ekey .. " definition", T.GetDefinitionInfo, e.definitionID)
                            entry.spell = fields(def, "spellID overriddenSpellID")
                        end
                        entry.canPurchase = read(ekey .. " can purchase", T.CanPurchaseRank, cfg, id, entryID)
                    end
                end
            end
        end
    end
    return sample
end

SLASH_FT09READ1 = "/ft09"
SlashCmdList.FT09READ = function(text)
    local tag = (text or ""):match("^%s*([%a_]+)%s*$")
    tag = tag and tag:upper()
    if not tag or not labels[tag] then
        print("FT09 labels: BASE CAP NO_PRE WITH_PRE LEGAL PERSIST BUDGET TIER MOVE CONTROL")
        return
    end
    if FT09Evidence ~= nil and (type(FT09Evidence) ~= "table" or FT09Evidence.schema ~= 1
        or type(FT09Evidence.samples) ~= "table") then
        print("FT09 existing file has another format. Preserve it separately.")
        return
    end
    local ok, sample, reason = pcall(snapshot, tag)
    if not ok or not sample then
        print("FT09", reason or "Read unavailable. Keep a screenshot; no sample was appended.")
        return
    end
    FT09Evidence = FT09Evidence or {schema=1, samples={}}
    local samples = FT09Evidence.samples
    samples[#samples+1] = sample
    print("FT09", #samples, tag, "gaps", #sample.gaps)
end
```

The snapshot retains the actual queried config, IDs, numeric fields, booleans, staged/committed currency views, conditions, visible outgoing edges and read gaps. A nil return stays absent; an explicit false, zero or empty list survives. `/ft09` never requests a purchase, refund or commit. The labels describe the investigator's intent. Whether a rank persisted, a request reached the server, or a displayed rule applies to other ranks is assessed from the linked controls and screenshots. [Build-specific API evidence](V02_TALENT_ACQUISITION.md#the-interface-on-this-build)
