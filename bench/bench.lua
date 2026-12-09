-- keyring's operations for the kit's bench: this module under neoc, on a `mock()` store (in memory: the bench never
-- reaches a person's credential store).
--
-- The reference is bench.lute.luau: a keyed in-memory mock store written in Luau on Lute, doing the same calls with the
-- same inputs and outputs. It is not a platform keyring (Lute's libraries and OpenResty have no credential store to
-- measure against), so what the ratios say is how this module compares with a plain table in the same runtime, not
-- with a client of any real store. The credential `get_password` reads holds text; the one that `get_secret` and
-- `set_secret` use holds the bytes that are not.
local harness = require("harness")
local workloads = require("workloads")

-- Under neoc the module loads; under the reference's LuaJIT it does not.
local found, keyring = pcall(require, "keyring")

local store, entry, blob, seeded = nil, nil, nil, nil
if found then
	store = assert(keyring.mock())
	entry = assert(store:entry(workloads.service, workloads.user))
	assert(entry:set_password(workloads.password))
	blob = assert(store:entry(workloads.service, workloads.blob_user))
	assert(blob:set_secret(workloads.secret))
	for i = 1, workloads.crowd do
		local other = assert(store:entry(workloads.service, workloads.name(i)))
		assert(other:set_password(workloads.password))
	end
	seeded = entry
end

-- An operation: its name, and the call and the check when this side can make it.
local function operation(name, call, check)
	if not seeded then
		return { name = name }
	end
	return { name = name, fn = call, check = check }
end

local operations = {
	operation("entry", function()
		return assert(store:entry(workloads.service, workloads.user))
	end, function(made)
		return "entry " .. table.concat({ made:get_specifiers() }, "/")
	end),
	operation("get_password", function()
		return assert(entry:get_password())
	end, function(password)
		return "get_password " .. password
	end),
	operation("set_password", function()
		return assert(entry:set_password(workloads.password))
	end, function(done)
		return "set_password " .. tostring(done)
	end),
	operation("get_secret", function()
		return assert(blob:get_secret())
	end, function(secret)
		return "get_secret " .. #secret
	end),
	operation("set_secret", function()
		return assert(blob:set_secret(workloads.secret))
	end, function(done)
		return "set_secret " .. tostring(done)
	end),
	operation("get_absent", function()
		local missing = assert(store:entry(workloads.service, "nobody"))
		return missing:get_password() == nil
	end, function(absent)
		return "get_absent " .. tostring(absent)
	end),
	operation("search_all", function()
		return assert(store:search())
	end, function(entries)
		return "search_all " .. #entries
	end),
	operation("search_service_user", function()
		return assert(store:search({ service = workloads.service, user = workloads.user }))
	end, function(entries)
		return "search_service_user " .. #entries
	end),
}
harness.run(operations)
