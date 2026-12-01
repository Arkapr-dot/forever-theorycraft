local _, toolkit = ...

local labels = {
    BASE = true, CAP = true, NO_PRE = true, WITH_PRE = true, LEGAL = true,
    PERSIST = true, BUDGET = true, TIER = true, MOVE = true, CONTROL = true,
}

local function sampleCount(db)
    if db == nil then return 0 end
    if type(db) ~= "table" or db.schema ~= 1 or type(db.samples) ~= "table" then return nil end
    local count, last = 0, 0
    for i, sample in pairs(db.samples) do
        if type(i) ~= "number" or i < 1 or i % 1 ~= 0 or type(sample) ~= "table" then return nil end
        count = count + 1
        last = math.max(i, last)
    end
    if count == last then return count end
end

SLASH_FT_RESEARCH_TOOLKIT1 = "/ftrt"
SLASH_FT_RESEARCH_TOOLKIT2 = "/ftresearch"
SlashCmdList.FT_RESEARCH_TOOLKIT = function(text)
    local tag = (text or ""):match("^%s*([%a_]+)%s*$")
    tag = tag and tag:upper()
    if tag ~= "STATUS" and not labels[tag] then
        print("FT Research Toolkit | /ftrt BASE to capture, /ftrt STATUS for saved count.")
        print("Labels: BASE CAP NO_PRE WITH_PRE LEGAL PERSIST BUDGET TIER MOVE CONTROL")
        return
    end
    local count = sampleCount(ForeverTheorycraftResearchDB)
    if not count then
        print("FT Research Toolkit | Existing evidence format unreadable. Preserve the file separately.")
        return
    end
    if tag == "STATUS" then
        print("FT Research Toolkit | Saved samples:", count)
        return
    end
    local ok, sample, reason = pcall(toolkit.capture, tag)
    if not ok or not sample then
        print("FT Research Toolkit | No sample saved.", reason or "A client read failed.")
        return
    end
    if not ForeverTheorycraftResearchDB then ForeverTheorycraftResearchDB = { schema = 1, samples = {} } end
    ForeverTheorycraftResearchDB.samples[count + 1] = sample
    local scope = sample.reviewedBuild and "71139" or "unreviewed build"
    print("FT Research Toolkit | Saved", count + 1, tag, sample.class, sample.level, scope, "gaps", #sample.gaps)
end
