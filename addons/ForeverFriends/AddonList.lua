-- Pure part: chooses the addon list of docs/CONTRACT.md §3.5 from what the client said about each
-- addon folder. No client globals (the lint enforces it). Loaded after Snapshot.lua, for ns.usable.
local _, ns = ...

ns.MAX_ADDONS = 200
ns.MAX_ADDON_TEXT = 255 -- bytes of a title or a version

local OURS = { ForeverFriends = true, ForeverFriendsData = true }

local function text(v)
    v = ns.usable(v, "string")
    if v and #v <= ns.MAX_ADDON_TEXT then
        return v
    end
end

-- `getAddon(i)` returns a table with the raw client values of one folder: folder, security, group,
-- title, version, state. Returns the list, or nil, meaning "keep the old one": the count is unusable
-- or 0, or one folder's name is, since a list with a hole would look like a removed addon.
function ns.chooseAddons(count, getAddon)
    count = ns.usable(count, "count")
    if not count or count == 0 then
        return nil
    end
    local addons, folders = {}, {}
    for i = 1, count do
        local addon = getAddon(i)
        local folder = ns.usable(addon.folder, "string")
        if not folder then
            return nil
        end
        addons[i], folders[folder] = addon, true
    end
    local list = {}
    for _, addon in ipairs(addons) do
        local folder, group = addon.folder, ns.usable(addon.group, "string")
        -- A part of another folder's addon is not a line of the game's list with its groups closed.
        local part = group and group ~= folder and folders[group]
        local games = ns.usable(addon.security, "string") == "SECURE" or folder:sub(1, 9) == "Blizzard_"
        if not (part or games or OURS[folder]) then
            list[#list + 1] = {
                folder = folder,
                title = text(addon.title),
                version = text(addon.version),
                off = ns.usable(addon.state, "count") == 0 or nil,
            }
            if #list == ns.MAX_ADDONS then
                break
            end
        end
    end
    return list
end
