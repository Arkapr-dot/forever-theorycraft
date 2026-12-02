local _, toolkit = ...

local currencyFields = { ids = "traitCurrencyID", numbers = "quantity spent", optionalNumbers = "maxQuantity spentInTree" }
local displayFields = { ids = "groupID treeID skillLineID", numbers = "orderIndex" }
local nodeFields = {
    ids = "ID", numbers = "posX posY type flags ranksPurchased ranksIncreased activeRank currentRank maxRanks totalMaxRanks",
    flags = "canPurchaseRank canRefundRank isAvailable isVisible isDisplayError meetsEdgeRequirements",
    optionalNumbers = "subTreeID", optionalFlags = "subTreeActive",
}
local conditionFields = {
    ids = "condID", numbers = "type", flags = "isAlwaysMet isMet isGate isSufficient",
    optionalNumbers = "ranksGranted playerLevel traitCurrencyID spentAmountRequired questID achievementID specSetID traitCondAccountElementID",
}
local entryRankFields = { ids = "entryID", numbers = "rank" }
local entryFields = { numbers = "type maxRanks", flags = "isAvailable isDisplayError", optionalNumbers = "definitionID subTreeID" }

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
local fieldTypes = {
    identifier = function(v) return type(v) == "number" and v >= 0 and v % 1 == 0 end,
    number = function(v) return type(v) == "number" and v > -math.huge and v < math.huge end,
    boolean = function(v) return type(v) == "boolean" end,
}

local function fields(sample, at, row, spec)
    if row == nil then return nil end
    if type(row) ~= "table" then
        gap(sample, at, "expected a record")
        return nil
    end
    local out = {}
    local function copy(names, expected, required)
        for key in (names or ""):gmatch("%S+") do
            local value = row[key]
            if fieldTypes[expected](value) then
                out[key] = value
            elseif required or value ~= nil then
                gap(sample, at .. "." .. key, "missing or invalid " .. expected)
            end
        end
    end
    copy(spec.ids, "identifier", true)
    copy(spec.numbers, "number", true)
    copy(spec.flags, "boolean", true)
    copy(spec.optionalNumbers, "number", false)
    copy(spec.optionalFlags, "boolean", false)
    if not spec.ids and not spec.numbers and not spec.flags and not next(out) then
        gap(sample, at, "no captured fields")
        return nil
    end
    return out
end

-- Hash bytes and positional ID lists must be complete before their callers can use them.
local function copyList(sample, at, list)
    if type(list) == "table" then
        local out, count, last = {}, 0, 0
        for i, value in pairs(list) do
            if type(i) ~= "number" or i < 1 or i % 1 ~= 0 or type(value) ~= "number" then
                gap(sample, at, "invalid list entry")
                return nil
            end
            out[i] = value
            count = count + 1
            last = math.max(last, i)
        end
        if last == count then return out end
    end
    gap(sample, at, "list incomplete or unavailable")
end

-- Keep source positions so a gap and a partially observed row can be traced to the same entry.
local function copyRows(sample, at, list, spec, extend)
    if type(list) ~= "table" then
        gap(sample, at, "record list unavailable")
        return nil
    end
    local indices = {}
    for i in pairs(list) do
        if type(i) == "number" and i >= 1 and i % 1 == 0 then
            indices[#indices + 1] = i
        else
            gap(sample, at, "invalid list index")
        end
    end
    table.sort(indices)
    local out, previous = {}, 0
    for _, i in ipairs(indices) do
        if i > previous + 1 then
            gap(sample, at .. "[" .. (previous + 1) .. "]", "missing list entries before index " .. i)
        end
        local loc = at .. "[" .. i .. "]"
        local row = list[i]
        local ok, record = pcall(fields, sample, loc, row, spec)
        if not ok then
            gap(sample, loc, "unreadable record")
        elseif record then
            if extend and not pcall(extend, record, row, loc) then gap(sample, loc, "unreadable nested data") end
            if next(record) then out[i] = record end
        end
        previous = i
    end
    if next(out) or next(list) == nil then return out end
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
    local function list(label, spec, fn, ...)
        local raw = query(label, fn, ...)
        if not raw then return nil end
        if spec then return copyRows(sample, at .. " " .. label, raw, spec) end
        return copyList(sample, at .. " " .. label, raw)
    end

    tree.hash = list("hash", nil, traits.GetTreeHash, treeID)
    local info = query("info", traits.GetTreeInfo, config, treeID)
    if info then
        tree.flags = fields(sample, at, info, { ids = "ID", flags = "cannotRefund", optionalNumbers = "rootNodeID" })
        tree.gates = copyRows(sample, at .. " gates", info.gates, { ids = "topLeftNodeID conditionID" })
        for _, gate in pairs(tree.gates or {}) do condition(gate.conditionID) end
    end
    tree.committedCurrency = list("committed currency", currencyFields, traits.GetTreeCurrencyInfo, config, treeID, true)
    tree.previewCurrency = list("preview currency", currencyFields, traits.GetTreeCurrencyInfo, config, treeID, false)
    tree.displayGroups = list("display groups", displayFields, traits.GetGroupDisplayInfoByTreeID, treeID)
    if tree.displayGroups then
        local ids, missing = {}, {}
        for _, group in pairs(tree.displayGroups) do
            local id = group.groupID
            if id and not missing[id] then
                ids[#ids + 1] = id
                missing[id] = true
            end
        end
        table.sort(ids)
        if #ids > 0 then
            local balances = query("group currency", traits.GetGroupCurrencyInfo, config, ids)
            if balances then
                local loc = at .. " group currency"
                tree.groupCurrency = copyRows(sample, loc, balances, { ids = "traitNodeGroupID" }, function(record, raw, rowAt)
                    if record.traitNodeGroupID then missing[record.traitNodeGroupID] = nil end
                    record.currencies = copyRows(sample, rowAt .. ".currencyInfos", raw.currencyInfos, currencyFields)
                end)
                for _, id in ipairs(ids) do
                    if missing[id] then gap(sample, loc .. " group " .. id, "no identified row returned") end
                end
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
            local node = fields(sample, loc, info, nodeFields)
            tree.nodes[nodeID] = node
            node.groupIDs = copyList(sample, loc .. " groups", info.groupIDs)
            node.conditionIDs = copyList(sample, loc .. " conditions", info.conditionIDs)
            node.entryIDs = copyList(sample, loc .. " entries", info.entryIDs)
            node.committedEntryIDs = copyList(sample, loc .. " committed entries", info.entryIDsWithCommittedRanks)
            node.activeEntry = fields(sample, loc .. " active entry", info.activeEntry, entryRankFields)
            node.nextEntry = fields(sample, loc .. " next entry", info.nextEntry, entryRankFields)
            node.edges = copyRows(sample, loc .. " edges", info.visibleEdges, { ids = "targetNode", numbers = "type visualStyle", flags = "isActive" })
            node.costs = list(loc .. " cost", { ids = "ID", numbers = "amount" }, traits.GetNodeCost, config, nodeID)
            for _, id in ipairs(node.conditionIDs or {}) do condition(id) end
            if node.entryIDs then node.entries = {} end
            for _, entryID in ipairs(node.entryIDs or {}) do
                local entryLoc = "entry " .. entryID
                local e = read(sample, entryLoc, "table", traits.GetEntryInfo, config, entryID)
                if e then
                    local entry = fields(sample, entryLoc, e, entryFields)
                    node.entries[entryID] = entry
                    if type(info.entryIDToRanksIncreased) == "table" then
                        local granted = info.entryIDToRanksIncreased[entryID]
                        if type(granted) == "number" then entry.ranksIncreased = granted end
                    end
                    entry.conditionIDs = copyList(sample, entryLoc .. " conditions", e.conditionIDs)
                    for _, id in ipairs(entry.conditionIDs or {}) do condition(id) end
                    if entry.definitionID then
                        local def = read(sample, entryLoc .. " definition", "table", traits.GetDefinitionInfo, entry.definitionID)
                        entry.spell = fields(sample, entryLoc .. " definition", def, { optionalNumbers = "spellID overriddenSpellID" })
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
        sample.conditions[id] = fields(sample, "condition " .. id, c, conditionFields)
    end
    for _, treeID in ipairs(treeIDs) do
        sample.trees[#sample.trees + 1] = captureTree(sample, traits, config, treeID, condition)
    end
    return sample
end
