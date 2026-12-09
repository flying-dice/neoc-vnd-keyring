-- keyring's reference for the kit's bench: the same calls as bench.lua, on a keyed in-memory mock credential store
-- written in Luau for this bench, on the pinned Lute. It is NOT a platform keyring and NOT a published library: Lute's
-- libraries have no credential store (@lute/system reads memory, the host and the processor; @std has no secrets), so
-- the only reference that runs on both runtimes is a mock. It mirrors what `keyring.mock()` does (the keyring-core mock
-- store), so each operation takes the same inputs and gives the same outputs:
--   * `entry` registers the (service, user) credential in the store at once, with no secret, and gives the same
--     credential back for the same pair;
--   * a password is its UTF-8 bytes, held as the one secret: `get_password` of a secret that is not UTF-8 is an error,
--     `get_secret` gives the bytes as they are, and a credential with no secret reads as nil;
--   * `search` walks the store in the order the credentials were made and keeps those whose service and user contain
--     the given ones as plain substrings (a missing one matches all), credentials with no secret included.
-- Read the ratio that way: this compares the module (a Rust store behind a Luau binding: a call crosses into native
-- code, and `search` builds an object for each credential it finds) with a table in the same runtime's own language,
-- not a client of any real credential store. It is not an apples-to-apples claim about the binding. Nothing here
-- opens, reads or writes an operating-system credential store or a real secret.
-- Lute hands a script its arguments through @lute/process, so the script passes them to the harness.
local harness = require("./harness")
local process = require("@lute/process")
local workloads = require("./workloads")

local Entry = {}
Entry.__index = Entry

-- The credential's secret as text, or nil when it has none: a secret that is not UTF-8 is an error, as in the module.
function Entry.get_password(self)
	local secret = self.credential.secret
	if secret == nil then
		return nil
	end
	if utf8.len(secret) == nil then
		error("the secret is not UTF-8")
	end
	return secret
end

function Entry.set_password(self, password: string)
	self.credential.secret = password
	return true
end

function Entry.get_secret(self)
	return self.credential.secret
end

function Entry.set_secret(self, secret: string)
	self.credential.secret = secret
	return true
end

function Entry.get_specifiers(self)
	return self.credential.service, self.credential.user
end

local Store = {}
Store.__index = Store

local function new_store()
	-- every credential in the order it was made, and the same ones by service, then user
	return setmetatable({ list = {}, keyed = {} }, Store)
end

function Store.entry(self, service: string, user: string)
	local users = self.keyed[service]
	if users == nil then
		users = {}
		self.keyed[service] = users
	end
	local credential = users[user]
	if credential == nil then
		credential = { service = service, user = user, secret = nil }
		users[user] = credential
		table.insert(self.list, credential)
	end
	return setmetatable({ credential = credential }, Entry)
end

function Store.search(self, spec)
	local service = spec and spec.service or ""
	local user = spec and spec.user or ""
	local found = {}
	for _, credential in self.list do
		if string.find(credential.service, service, 1, true) and string.find(credential.user, user, 1, true) then
			table.insert(found, setmetatable({ credential = credential }, Entry))
		end
	end
	return found
end

-- The same store, seeded as bench.lua seeds the module's.
local store = new_store()
local entry = store:entry(workloads.service, workloads.user)
entry:set_password(workloads.password)
local blob = store:entry(workloads.service, workloads.blob_user)
blob:set_secret(workloads.secret)
for i = 1, workloads.crowd do
	store:entry(workloads.service, workloads.name(i)):set_password(workloads.password)
end

harness.run({
	{
		name = "entry",
		fn = function()
			return store:entry(workloads.service, workloads.user)
		end,
		check = function(made)
			local service, user = made:get_specifiers()
			return "entry " .. service .. "/" .. user
		end,
	},
	{
		name = "get_password",
		fn = function()
			return entry:get_password()
		end,
		check = function(password)
			return "get_password " .. tostring(password)
		end,
	},
	{
		name = "set_password",
		fn = function()
			return entry:set_password(workloads.password)
		end,
		check = function(done)
			return "set_password " .. tostring(done)
		end,
	},
	{
		name = "get_secret",
		fn = function()
			return blob:get_secret()
		end,
		check = function(secret)
			return "get_secret " .. #secret
		end,
	},
	{
		name = "set_secret",
		fn = function()
			return blob:set_secret(workloads.secret)
		end,
		check = function(done)
			return "set_secret " .. tostring(done)
		end,
	},
	{
		name = "get_absent",
		fn = function()
			local missing = store:entry(workloads.service, "nobody")
			return missing:get_password() == nil
		end,
		check = function(absent)
			return "get_absent " .. tostring(absent)
		end,
	},
	{
		name = "search_all",
		fn = function()
			return store:search()
		end,
		check = function(entries)
			return "search_all " .. #entries
		end,
	},
	{
		name = "search_service_user",
		fn = function()
			return store:search({ service = workloads.service, user = workloads.user })
		end,
		check = function(entries)
			return "search_service_user " .. #entries
		end,
	},
}, process.args)
