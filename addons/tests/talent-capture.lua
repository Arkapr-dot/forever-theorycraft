-- Synthetic client for testing the shipped TOC, slash command and SavedVariables.
-- Run against an extracted ZIP with Lua 5.1, or locally with texlua.
local folder = assert(arg[1], "pass the extracted ForeverTheorycraftResearchToolkit directory")
local addon = "ForeverTheorycraftResearchToolkit"
local toc, files = {}, {}
for line in io.lines(folder .. "/" .. addon .. ".toc") do
    line = line:gsub("\r$", "")
    local key, value = line:match("^## (%w+): (.+)$")
    if key then toc[key] = value
    elseif line ~= "" then files[#files + 1] = line end
end
assert(toc.Interface == "16001" and toc.Title == "Forever Theorycraft Research Toolkit")
assert(toc.SavedVariables == "ForeverTheorycraftResearchDB" and #files == 2)

local class, race, level, root = "WARLOCK", "Troll", 28, 100
local version, build, interface = "1.60.1", "71139", 16001
local active, groupConfig, conditionReads, gameReads = 91, 91, 0, 0
local unapproved, messages, currencies = {}, {}, {}
local traits = {}
local client = {
    math = math, type = type, pairs = pairs, ipairs = ipairs, tonumber = tonumber,
    tostring = tostring, pcall = pcall, next = next, table = { sort = table.sort }, SlashCmdList = {},
    print = function(...) messages[#messages + 1] = {...} end,
    WOW_PROJECT_ID = 18, WOW_PROJECT_CAMELOT = 18,
    GetBuildInfo = function()
        gameReads = gameReads + 1
        return version, build, "build date", interface
    end,
    GetLocale = function() return "enUS" end,
    GetCurrentRegion = function() return 3 end,
    GetServerTime = function() return 1234567890 end,
    UnitClass = function(unit) assert(unit == "player") return "PRIVATE", class, root + 1 end,
    UnitRace = function(unit) assert(unit == "player") return "PRIVATE", race, root + 2 end,
    UnitLevel = function(unit) assert(unit == "player") return level end,
    C_ClassTalents = { GetActiveConfigID = function() return active end },
    C_SpecializationInfo = {
        GetActiveSpecGroup = function() return 1 end,
        GetCombatConfigIDForSpecGroup = function(group) assert(group == 1) return groupConfig end,
    },
    C_Traits = traits,
}
local function forbidden(_, key)
    if key == "ForeverTheorycraftResearchDB" then return nil end
    unapproved[#unapproved + 1] = key
    error("unexpected API " .. key)
end
setmetatable(client, { __index = forbidden })
setmetatable(traits, { __index = forbidden })
local seenRoots = {}
function traits.GetConfigInfo(cfg)
    assert(cfg == active)
    return { treeIDs = {root, root + 10}, name = "PRIVATE" }
end
function traits.GetStagedChanges() end -- documented no-pending return on 71139
function traits.GetTreeHash(id) return {0, id} end
function traits.GetTreeInfo(cfg, id)
    assert(cfg == active)
    return { ID = id, cannotRefund = false, gates = {{topLeftNodeID = id + 1, conditionID = 8}}, titleText = "PRIVATE" }
end
function traits.GetConditionInfo(cfg, id)
    assert(cfg == active and id == 8)
    conditionReads = conditionReads + 1
    return { condID = 8, type = 1, isAlwaysMet = false, isMet = false, isGate = true, isSufficient = false, spentAmountRequired = 0 }
end
function traits.GetTreeCurrencyInfo(cfg, id, excludeStaged)
    assert(cfg == active)
    currencies[#currencies + 1] = {id, excludeStaged}
    return {{traitCurrencyID = 7, quantity = excludeStaged and 0 or 1, spent = 9}}
end
function traits.GetGroupDisplayInfoByTreeID(id)
    return {{groupID = id + 2, treeID = id, skillLineID = 3, orderIndex = 0, displayName = "PRIVATE"}}
end
function traits.GetGroupCurrencyInfo(cfg, groups)
    assert(cfg == active and #groups == 1)
    return {{traitNodeGroupID = groups[1], currencyInfos = {{traitCurrencyID = 7, quantity = 0, spent = 2}}}}
end
function traits.GetTreeNodes(id)
    seenRoots[#seenRoots + 1] = id
    return {id + 1}
end
local entries = {201, 202}
function traits.GetNodeInfo(cfg, node)
    assert(cfg == active)
    return {
        ID = node, posX = 0, posY = 1, type = 2, flags = 0, ranksPurchased = 0, ranksIncreased = 1,
        activeRank = 1, currentRank = 1, maxRanks = 2, totalMaxRanks = 2, isAvailable = false,
        canPurchaseRank = false, canRefundRank = false, isVisible = true, isDisplayError = false, meetsEdgeRequirements = true,
        activeEntry = {entryID = 201, rank = 1}, entryIDs = entries,
        entryIDsWithCommittedRanks = {}, entryIDToRanksIncreased = {[201] = 1, [202] = 0},
        groupIDs = {node + 1}, conditionIDs = {8}, visibleEdges = {{targetNode = node + 2, type = 3, visualStyle = 0, isActive = false}},
    }
end
function traits.GetNodeCost() return {{ID = 7, amount = 0}} end
function traits.GetEntryInfo(_, entry)
    if entry == 202 then return {subTreeID = 22, type = 1, maxRanks = 1, conditionIDs = {}, isAvailable = true, isDisplayError = false} end
    return {definitionID = 31, type = 0, maxRanks = 2, conditionIDs = {8}, isAvailable = false, isDisplayError = false}
end
function traits.GetDefinitionInfo(id)
    assert(id == 31)
    return {spellID = 44, overrideDescription = "PRIVATE"}
end
function traits.CanPurchaseRank(_, _, entry) return entry == 202 end

local function loadAddon()
    local namespace = {}
    for _, file in ipairs(files) do
        local chunk
        if setfenv then -- Lua 5.1
            chunk = assert(loadfile(folder .. "/" .. file))
            setfenv(chunk, client)
        else
            chunk = assert(loadfile(folder .. "/" .. file, "t", client))
        end
        chunk(addon, namespace)
    end
    assert(client.SLASH_FT_RESEARCH_TOOLKIT1 == "/ftrt")
    return assert(client.SlashCmdList.FT_RESEARCH_TOOLKIT)
end
local command = loadAddon()
command("")
command("help")
command("BASE private text")
command("status")
assert(gameReads == 0 and client.ForeverTheorycraftResearchDB == nil)
command(" base ")
local db = assert(client.ForeverTheorycraftResearchDB)
local first = assert(db.samples[1])
assert(db.schema == 1 and #first.gaps == 0 and #first.trees == 2)
assert(first.product == "wowf" and first.build == "71139" and first.reviewedBuild)
assert(first.class == "WARLOCK" and first.race == "Troll" and first.level == 28 and first.regionID == 3)
assert(first.utcEpoch == 1234567890 and first.tag == "BASE" and first.config == active)
assert(first.staged.status == "none" and first.staged.form == "noReturn")
assert(conditionReads == 1 and first.conditions[8].isMet == false)
local tree = first.trees[1]
assert(tree.hash[1] == 0 and tree.gates[1].conditionID == 8)
assert(tree.committedCurrency[1].quantity == 0 and tree.previewCurrency[1].quantity == 1)
assert(tree.groupCurrency[1].traitNodeGroupID == 102 and tree.groupCurrency[1].currencies[1].spent == 2)
local node = tree.nodes[101]
assert(node.ranksPurchased == 0 and node.activeRank == 1 and node.maxRanks == 2)
assert(node.costs[1].amount == 0 and node.isAvailable == false and node.edges[1].type == 3)
assert(node.entries[201].spell.spellID == 44 and node.entries[201].canPurchase == false)
assert(node.entries[202].subTreeID == 22 and node.entries[202].ranksIncreased == 0)
assert(node.entries[202].spell == nil and node.entries[202].canPurchase == true)
assert(currencies[1][2] == true and currencies[2][2] == false)
entries[1] = 999
assert(node.entryIDs[1] == 201)
entries[1] = 201

-- A new login/class has different tree IDs. Keep the earlier capture as recorded.
class, race, level, root = "HUNTER", "Orc", 22, 400
local pending = {401}
traits.GetStagedChanges = function() return pending, {}, {} end
local costAPI = traits.GetNodeCost
traits.GetNodeCost = function() error("PRIVATE") end
command = loadAddon()
command("CONTROL")
local second = db.samples[2]
assert(first.class == "WARLOCK" and second.class == "HUNTER" and second.level == 22)
assert(seenRoots[3] == 400 and seenRoots[4] == 410 and second.trees[1].nodes[401])
assert(second.staged.status == "pending" and second.staged.purchases[1] == 401)
assert(second.trees[1].nodes[401].costs == nil and #second.gaps == 2)
pending[1] = 0
assert(second.staged.purchases[1] == 401)
traits.GetNodeCost = costAPI

-- Refuse incompatible identities and mismatched active configs without appending.
groupConfig = 92
command("LEGAL")
groupConfig = active
client.WOW_PROJECT_ID = 1
command("BASE")
client.WOW_PROJECT_ID, interface = 18, 123
command("BASE")
interface = 16001
assert(#db.samples == 2)
build = "71140"
command("PERSIST")
assert(#db.samples == 2)
traits.GetStagedChanges = function() end
command("BASE")
assert(db.samples[3].reviewedBuild == false and db.samples[3].build == "71140")
assert(db.samples[3].staged.status == "unknown" and #db.samples[3].gaps > 0)
build = "71139"
traits.GetStagedChanges = function() error("PRIVATE") end
command("BASE")
assert(db.samples[4].staged.status == "unknown")
traits.GetStagedChanges = function() return {}, {}, {} end
command("BASE")
assert(db.samples[5].staged.status == "none" and #db.samples[5].staged.purchases == 0)
active, groupConfig = nil, nil
command("BASE")
assert(db.samples[6].config == nil and db.samples[6].trees == nil and #db.samples[6].gaps > 0)
active, groupConfig = 91, 91
traits.CanPurchaseRank = false -- API missing
traits.GetTreeHash = function() return {[2] = 4} end -- interrupted/incomplete list
command("BASE")
local partial = db.samples[7]
assert(partial.trees[1].hash == nil and partial.trees[1].nodes[401].entries[201].canPurchase == nil)
assert(#partial.gaps > 0 and partial.trees[1].nodes[401].costs[1].amount == 0)
traits.GetConfigInfo = function() return nil end
command("BASE")
assert(db.samples[8].config == 91 and db.samples[8].staged == nil and db.samples[8].trees == nil)

-- A bad group or currency row must not hide later evidence or poison the active tree.
traits.GetConfigInfo = function() return {treeIDs = {root}} end
traits.GetTreeHash = function() return {0} end
traits.CanPurchaseRank = function() return false end
local function display(id)
    return {groupID = id, treeID = root, skillLineID = 5, orderIndex = 0}
end
traits.GetGroupDisplayInfoByTreeID = function()
    return {display(8), display(17), display(19)}
end
local function currency(id)
    return {traitCurrencyID = id, quantity = 0, spent = 2}
end
local balanceQueries = 0
traits.GetGroupCurrencyInfo = function(_, groups)
    balanceQueries = balanceQueries + 1
    assert(#groups == 3 and groups[1] == 8 and groups[2] == 17 and groups[3] == 19)
    return {
        [1] = {traitNodeGroupID = 17, currencyInfos = {currency(9)}},
        [2] = "PRIVATE",
        [4] = {currencyInfos = {currency(10)}},
        [5] = setmetatable({}, {__index = function() error("PRIVATE") end}),
        [6] = {traitNodeGroupID = 19, currencyInfos = false},
        [7] = {traitNodeGroupID = 8, currencyInfos = {
            [1] = false, [3] = currency(nil), [4] = {traitCurrencyID = 11, quantity = false}, [5] = currency(12),
        }},
        [8] = setmetatable({traitNodeGroupID = 19}, {__index = function() error("PRIVATE") end}),
    }
end
command("BASE")
local observed = assert(db.samples[9], "malformed group currency aborted the snapshot")
local recovered = observed.trees[1]
assert(balanceQueries == 1 and recovered.nodes[401] and db.samples[1] == first)
local balances = recovered.groupCurrency
assert(balances[1].currencies[1].traitCurrencyID == 9)
assert(balances[2] == nil and balances[3] == nil and balances[5] == nil)
assert(balances[4].traitNodeGroupID == nil and balances[4].currencies[1].traitCurrencyID == 10)
assert(balances[6].traitNodeGroupID == 19 and balances[6].currencies == nil)
assert(balances[8].traitNodeGroupID == 19 and balances[8].currencies == nil)
local remaining = balances[7].currencies
assert(balances[7].traitNodeGroupID == 8 and remaining[1] == nil and remaining[2] == nil)
assert(remaining[3].traitCurrencyID == nil and remaining[3].quantity == 0)
assert(remaining[4].traitCurrencyID == 11 and remaining[4].quantity == nil and remaining[4].spent == nil)
assert(remaining[5].traitCurrencyID == 12 and remaining[5].spent == 2)
local gaps = {}
for _, item in ipairs(observed.gaps) do gaps[item.at] = item.reason end
for _, path in ipairs({
    "group currency[2]", "group currency[3]", "group currency[4].traitNodeGroupID",
    "group currency[5]", "group currency[6].currencyInfos", "group currency[7].currencyInfos[1]",
    "group currency[7].currencyInfos[2]", "group currency[7].currencyInfos[3].traitCurrencyID",
    "group currency[7].currencyInfos[4].quantity", "group currency[7].currencyInfos[4].spent", "group currency[8]",
}) do
    assert(gaps["tree 400 " .. path], "unreported gap at " .. path)
end
assert(not gaps["tree 400 group currency[7].currencyInfos[5].maxQuantity"])

-- Send only identified groups, even after a hole. Retain unidentified rows as partial evidence.
traits.GetGroupDisplayInfoByTreeID = function()
    return {display(17), [3] = display(nil), [4] = display(false), [5] = display(8), [6] = display(1.5)}
end
traits.GetGroupCurrencyInfo = function(_, groups)
    balanceQueries = balanceQueries + 1
    assert(#groups == 2 and groups[1] == 8 and groups[2] == 17)
    return {}
end
command("BASE")
local unanswered = db.samples[10]
assert(balanceQueries == 2 and next(unanswered.trees[1].groupCurrency) == nil)
local displayGroups = unanswered.trees[1].displayGroups
assert(displayGroups[3].groupID == nil and displayGroups[3].orderIndex == 0)
assert(displayGroups[4].groupID == nil and displayGroups[5].groupID == 8)
assert(displayGroups[6].groupID == nil and displayGroups[6].treeID == root)
gaps = {}
for _, item in ipairs(unanswered.gaps) do gaps[item.at] = item.reason end
assert(gaps["tree 400 display groups[2]"] and gaps["tree 400 display groups[3].groupID"])
assert(gaps["tree 400 display groups[4].groupID"] and gaps["tree 400 group currency group 8"])
assert(gaps["tree 400 display groups[6].groupID"])
assert(gaps["tree 400 group currency group 17"])
traits.GetGroupDisplayInfoByTreeID = function() return {display(nil)} end
command("BASE")
local unidentified = db.samples[11]
assert(balanceQueries == 2 and unidentified.trees[1].groupCurrency == nil)
assert(#unidentified.gaps == 1 and unidentified.gaps[1].at == "tree 400 display groups[1].groupID")

local function inspect(value)
    if type(value) == "table" then
        for key, child in pairs(value) do inspect(key) inspect(child) end
    else
        assert(value ~= "PRIVATE" and type(value) ~= "function")
    end
end
inspect(db)
inspect(messages)
local incompatible = {schema = 2, samples = {{}}}
client.ForeverTheorycraftResearchDB = incompatible
command("BASE")
assert(client.ForeverTheorycraftResearchDB == incompatible and #incompatible.samples == 1)
local sparse = {schema = 1, samples = {[2] = {}}}
client.ForeverTheorycraftResearchDB = sparse
command("BASE")
assert(sparse.samples[1] == nil and sparse.samples[3] == nil)
assert(#unapproved == 0, table.concat(unapproved, ", "))
print("Passed packaged TOC, manual capture, cross-class inventories, sparse and malformed currency rows, required fields, privacy and persistence checks.")
