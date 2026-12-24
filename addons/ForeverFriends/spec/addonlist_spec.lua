local wow = require("wow")

describe("ForeverFriends addon list (simulated client)", function()
    local old = { list = { { folder = "Old" } } }

    -- Logs in with these folders and returns the list the addon wrote, by folder name.
    local function login(addons)
        wow.addons = addons or wow.addons
        wow.fire("PLAYER_LOGIN")
        local names = {}
        for _, entry in ipairs(ForeverFriendsDB.addons and ForeverFriendsDB.addons.list or {}) do
            names[#names + 1] = entry.folder
        end
        return names
    end

    before_each(function()
        wow.reset()
        wow.loadAddon("ForeverFriends")
        wow.fire("ADDON_LOADED", "ForeverFriends")
    end)

    it("writes the contract's entries in the client's order, off only when off for all", function()
        login({
            wow.addon("Zeta", { title = "|cff00ff00Zeta|r", version = "312", state = 1 }),
            wow.addon("Alpha", { state = 0 }),
        })
        assert.are.same({ list = {
            { folder = "Zeta", title = "|cff00ff00Zeta|r", version = "312" },
            { folder = "Alpha", title = "Alpha", version = "1.0", off = true },
        } }, ForeverFriendsDB.addons)
    end)

    it("leaves out the parts of a group, and only those", function()
        assert.are.same({ "Boss", "Orphan", "Loner" }, login({
            wow.addon("Boss_Raids", { group = "Boss" }), -- before its group's folder in the list
            wow.addon("Boss"),
            wow.addon("Orphan", { group = "NotInstalled" }),
            wow.addon("Loner", { group = false }),
        }))
    end)

    it("leaves out the game's own and ours, and writes the empty list that leaves", function()
        ForeverFriendsDB.addons = old
        login({
            wow.addon("SomethingOfTheGame", { security = "SECURE" }),
            wow.addon("Blizzard_Unmarked"),
            wow.addon("ForeverFriends"),
            wow.addon("ForeverFriendsData"),
        })
        assert.are.same({ list = {} }, ForeverFriendsDB.addons)
    end)

    it("leaves out a title or version that is missing, empty or over 255 bytes", function()
        login({
            wow.addon("None", { title = false, version = false }),
            wow.addon("Empty", { title = "", version = "" }),
            wow.addon("Long", { title = string.rep("t", 256), version = string.rep("v", 256) }),
            wow.addon("Full", { title = string.rep("t", 255), version = string.rep("v", 255) }),
        })
        assert.are.same({
            { folder = "None" }, { folder = "Empty" }, { folder = "Long" },
            { folder = "Full", title = string.rep("t", 255), version = string.rep("v", 255) },
        }, ForeverFriendsDB.addons.list)
    end)

    it("treats a secret value as none given", function()
        local s = wow.secret
        assert.are.same({ "A", "B" }, login({
            wow.addon("A", { title = s(), version = s(), security = s(), state = s() }),
            wow.addon("B", { group = s() }),
        }))
        assert.are.same({ folder = "A" }, ForeverFriendsDB.addons.list[1])
    end)

    it("treats a call that raises as none given", function()
        local function raising(name)
            wow.reset()
            wow.loadAddon("ForeverFriends")
            wow.fire("ADDON_LOADED", "ForeverFriends")
            _G.C_AddOns[name] = function() error("no such call") end
            ForeverFriendsDB.addons = old
            local part = wow.addon("Part", { group = "Main", state = 0 })
            login({ wow.addon("Main"), part, wow.addon("Off", { state = 0 }) })
            return ForeverFriendsDB.addons
        end
        local main = { folder = "Main", title = "Main", version = "1.0" }
        local off = { folder = "Off", title = "Off", version = "1.0", off = true }
        assert.are.equal(old, raising("GetNumAddOns"))
        assert.are.equal(old, raising("GetAddOnInfo"))
        local untitled = { { folder = "Main", version = "1.0" }, { folder = "Off", version = "1.0", off = true } }
        assert.are.same({ list = untitled }, raising("GetAddOnTitle"))
        -- No group either, so the part counts by itself.
        local ungrouped = {}
        for i, folder in ipairs({ "Main", "Part", "Off" }) do
            ungrouped[i] = { folder = folder, title = folder, off = folder ~= "Main" or nil }
        end
        assert.are.same({ list = ungrouped }, raising("GetAddOnMetadata"))
        main.off, off.off = nil, nil
        assert.are.same({ list = { main, off } }, raising("GetAddOnEnableState"))
    end)

    it("keeps the old list whole when the count or one folder's name is unusable", function()
        ForeverFriendsDB.addons = old
        login({}) -- the count is 0
        assert.are.equal(old, ForeverFriendsDB.addons)
        for _, count in ipairs({ wow.secret(), "2", 1.5 }) do
            _G.C_AddOns.GetNumAddOns = function() return count end
            login({ wow.addon("New") })
            assert.are.equal(old, ForeverFriendsDB.addons)
        end
        _G.C_AddOns.GetNumAddOns = function() return #wow.addons end
        for _, folder in ipairs({ wow.secret(), "" }) do
            login({ wow.addon("New"), wow.addon("x", { folder = folder }) })
            assert.are.equal(old, ForeverFriendsDB.addons)
        end
    end)

    it("writes the first 200 of those that count", function()
        local addons = { wow.addon("Blizzard_First") }
        for i = 1, 201 do addons[#addons + 1] = wow.addon("Addon" .. i) end
        local names = login(addons)
        assert.are.equal(200, #names)
        assert.are.equal("Addon1", names[1])
        assert.are.equal("Addon200", names[200])
    end)

    it("reads at login only, and a client without C_AddOns still records the character", function()
        login({ wow.addon("AtLogin") })
        wow.addons = { wow.addon("Later") }
        wow.fire("PLAYER_LOGOUT")
        assert.are.equal("AtLogin", ForeverFriendsDB.addons.list[1].folder)

        _G.C_AddOns, ForeverFriendsDB.addons, ForeverFriendsDB.characters = nil, nil, {}
        login()
        assert.is_nil(ForeverFriendsDB.addons)
        assert.is_table(ForeverFriendsDB.characters["Thrallina-TestRealm"])
    end)
end)
