local _, toolkit = ...

local currencyFields = "traitCurrencyID quantity maxQuantity spent spentInTree"
local nodeFields = "ID posX posY type flags subTreeID subTreeActive ranksPurchased ranksIncreased activeRank currentRank maxRanks totalMaxRanks canPurchaseRank canRefundRank isAvailable isVisible isDisplayError meetsEdgeRequirements"
local conditionFields = "condID type isAlwaysMet isMet isGate isSufficient ranksGranted playerLevel traitCurrencyID spentAmountRequired questID achievementID specSetID traitCondAccountElementID"

local function gap(sample, at, reason)
    sample.gaps[#sample.gaps + 1] = { at = at, reason = reason }
end

local function read(sample, at, expected, fn, ...)
    if type(fn) ~= "function" then
        gap(sample, at, "API unavailable")
        return nil
    end
    local ok, value = pcall(fn, ...)
    if ok and type(value) == expected then return value end
    gap(sample, at, ok and "missing or unexpected result" or "API read failed")
end

-- Only copy declared numeric and boolean fields. Some API objects also contain names and text.
local function fields(row, names)
    if type(row) ~= "table" then return nil end
    local out = {}
    for key in names:gmatch("%S+") do
        local value = row[key]
        if type(value) == "number" or type(value) == "boolean" then out[key] = value end
    end
    return out
end

-- A missing or malformed list must not become an observed empty list.
local function copyList(sample, at, list, names)
    if type(list) == "table" then
        local out, count, last = {}, 0, 0
        for i, value in pairs(list) do
            local selected
            if names then selected = fields(value, names)
            elseif type(value) == "number" then selected = value end
            if type(i) ~= "number" or i < 1 or i % 1 ~= 0 or selected == nil then
                gap(sample, at, "invalid list entry")
                return nil
            end
            out[i] = selected
            count = count + 1
            last = math.max(last, i)
        end
        if last == count then return out end
    end
    gap(sample, at, "list incomplete or unavailable")
end

local function stagedChanges(sample, traits, config)
    local fn = traits.GetStagedChanges
    if type(fn) == "function" then
        local ok, purchases, refunds, swaps = pcall(fn, config)
        if ok then
            -- On 71139 this particular API returns nothing when there are no pending edits.
            if purchases == nil and refunds == nil and swaps == nil and sample.reviewedBuild then
                return { status = "none", form = "noReturn" }
            end
            if type(purchases) == "table" and type(refunds) == "table" and type(swaps) == "table" then
                local p = copyList(sample, "staged purchases", purchases)
                local r = copyList(sample, "staged refunds", refunds)
                local s = copyList(sample, "staged selection swaps", swaps)
                if p and r and s then
                    local total = #p + #r + #s
                    return { status = total == 0 and "none" or "pending", purchases = p, refunds = r, swaps = s }
                end
            end
        end
    end
    gap(sample, "staged changes", "pending state unavailable")
    return { status = "unknown" }
end

local function captureTree(sample, traits, config, treeID, condition)
    local at = "tree " .. treeID
    local tree = { id = treeID }
    local function query(label, fn, ...)
        return read(sample, at .. " " .. label, "table", fn, ...)
    end
    local function list(label, names, fn, ...)
        local raw = query(label, fn, ...)
        if raw then return copyList(sample, at .. " " .. label, raw, names) end
    end

    tree.hash = list("hash", nil, traits.GetTreeHash, treeID)
    local info = query("info", traits.GetTreeInfo, config, treeID)
    if info then
        tree.flags = fields(info, "ID cannotRefund rootNodeID")
        tree.gates = copyList(sample, at .. " gates", info.gates, "topLeftNodeID conditionID")
        for _, gate in ipairs(tree.gates or {}) do condition(gate.conditionID) end
    end
    tree.committedCurrency = list("committed currency", currencyFields, traits.GetTreeCurrencyInfo, config, treeID, true)
    tree.previewCurrency = list("preview currency", currencyFields, traits.GetTreeCurrencyInfo, config, treeID, false)
    tree.displayGroups = list("display groups", "groupID treeID orderIndex skillLineID", traits.GetGroupDisplayInfoByTreeID, treeID)
    if tree.displayGroups then
        local ids = {}
        for _, group in ipairs(tree.displayGroups) do ids[#ids + 1] = group.groupID end
        local balances = query("group currency", traits.GetGroupCurrencyInfo, config, ids)
        if balances then
            tree.groupCurrency = {}
            for i, group in ipairs(balances) do
                local record = fields(group, "traitNodeGroupID")
                record.currencies = copyList(sample, at .. " group balances", group.currencyInfos, currencyFields)
                tree.groupCurrency[i] = record
            end
        end
    end

    tree.nodeIDs = list("nodes", nil, traits.GetTreeNodes, treeID)
    if not tree.nodeIDs then return tree end
    tree.nodes = {}
    for _, nodeID in ipairs(tree.nodeIDs) do
        local loc = "node " .. nodeID
        local info = read(sample, loc, "table", traits.GetNodeInfo, config, nodeID)
        if info then
            local node = fields(info, nodeFields)
            tree.nodes[nodeID] = node
            node.groupIDs = copyList(sample, loc .. " groups", info.groupIDs)
            node.conditionIDs = copyList(sample, loc .. " conditions", info.conditionIDs)
            node.entryIDs = copyList(sample, loc .. " entries", info.entryIDs)
            node.committedEntryIDs = copyList(sample, loc .. " committed entries", info.entryIDsWithCommittedRanks)
            node.activeEntry = fields(info.activeEntry, "entryID rank")
            node.nextEntry = fields(info.nextEntry, "entryID rank")
            node.edges = copyList(sample, loc .. " edges", info.visibleEdges, "targetNode type isActive visualStyle")
            node.costs = list(loc .. " cost", "ID amount", traits.GetNodeCost, config, nodeID)
            for _, id in ipairs(node.conditionIDs or {}) do condition(id) end
            if node.entryIDs then node.entries = {} end
            for _, entryID in ipairs(node.entryIDs or {}) do
                local entryLoc = "entry " .. entryID
                local e = read(sample, entryLoc, "table", traits.GetEntryInfo, config, entryID)
                if e then
                    local entry = fields(e, "definitionID subTreeID type maxRanks isAvailable isDisplayError")
                    node.entries[entryID] = entry
                    if type(info.entryIDToRanksIncreased) == "table" then
                        local granted = info.entryIDToRanksIncreased[entryID]
                        if type(granted) == "number" then entry.ranksIncreased = granted end
                    end
                    entry.conditionIDs = copyList(sample, entryLoc .. " conditions", e.conditionIDs)
                    for _, id in ipairs(entry.conditionIDs or {}) do condition(id) end
                    if entry.definitionID then
                        local def = read(sample, entryLoc .. " definition", "table", traits.GetDefinitionInfo, entry.definitionID)
                        entry.spell = fields(def, "spellID overriddenSpellID")
                    end
                    entry.canPurchase = read(sample, entryLoc .. " can purchase", "boolean", traits.CanPurchaseRank, config, nodeID, entryID)
                end
            end
        end
    end
    return tree
end

function toolkit.capture(tag)
    local version, build, buildDate, interface = GetBuildInfo()
    if WOW_PROJECT_ID ~= 18 or WOW_PROJECT_ID ~= WOW_PROJECT_CAMELOT or interface ~= 16001 then
        return nil, "Requires the Forever client and interface 16001."
    end
    if type(version) ~= "string" or not tonumber(build) then return nil, "Client build unavailable." end
    local reviewedBuild = version == "1.60.1" and tostring(build) == "71139"
    if not reviewedBuild and tag ~= "BASE" then
        return nil, "Only BASE is available on an unreviewed build."
    end
    local _, race, raceID = UnitRace("player")
    local _, class, classID = UnitClass("player")
    local level, utcEpoch = UnitLevel("player"), GetServerTime()
    if not class or not race or type(level) ~= "number" or level < 1 or type(utcEpoch) ~= "number" then
        return nil, "Player identity or server time unavailable."
    end
    local sample = {
        method = "FTResearchTalents/1", tag = tag, utcEpoch = utcEpoch, locale = GetLocale(),
        product = "wowf", project = WOW_PROJECT_ID, version = version, build = tostring(build),
        buildDate = buildDate, interface = interface, reviewedBuild = reviewedBuild,
        class = class, classID = classID, race = race, raceID = raceID, level = level, gaps = {},
    }
    sample.regionID = read(sample, "client region", "number", GetCurrentRegion)
    local spec, traits = C_SpecializationInfo or {}, C_Traits or {}
    sample.group = read(sample, "active group", "number", spec.GetActiveSpecGroup)
    if sample.group then
        sample.groupConfig = read(sample, "group config", "number", spec.GetCombatConfigIDForSpecGroup, sample.group)
    end
    sample.activeConfig = read(sample, "active config", "number", (C_ClassTalents or {}).GetActiveConfigID)
    if sample.groupConfig and sample.activeConfig and sample.groupConfig ~= sample.activeConfig then
        return nil, "Active and group configs differ. Reopen your active player talent window."
    end
    local config = sample.groupConfig or sample.activeConfig
    if not config then return sample end
    sample.config = config
    local info = read(sample, "config info", "table", traits.GetConfigInfo, config)
    if not info then return sample end
    sample.staged = stagedChanges(sample, traits, config)
    local treeIDs = copyList(sample, "config tree IDs", info.treeIDs)
    if not treeIDs then return sample end
    if #treeIDs == 0 then gap(sample, "config trees", "no loaded class tree") end
    sample.trees, sample.conditions = {}, {}
    local queried = {}
    local function condition(id)
        if not id or queried[id] then return end
        queried[id] = true
        local c = read(sample, "condition " .. id, "table", traits.GetConditionInfo, config, id)
        sample.conditions[id] = fields(c, conditionFields)
    end
    for _, treeID in ipairs(treeIDs) do
        sample.trees[#sample.trees + 1] = captureTree(sample, traits, config, treeID, condition)
    end
    return sample
end
