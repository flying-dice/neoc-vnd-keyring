-- The credentials keyring is measured with, defined once. Plain Lua that runs unchanged under neoc (Luau) and
-- OpenResty's LuaJIT: bench.lua times calls on a mock store seeded with them, and benches/units.rs counts the
-- instructions of the same calls.
local workloads = {}

workloads.service = "example.com"
workloads.user = "ada"
workloads.password = "correct horse battery staple"
-- The user name of the credential that holds the secret below, apart from `user`'s: a secret that is not UTF-8 cannot
-- be read back as a password, so the credential `get_password` reads must never hold it.
workloads.blob_user = "blob"
-- Bytes that are not text: a NUL, a byte over 127 and a run of every value.
workloads.secret = "\0\255binary\0" .. string.rep("0123456789abcdef", 16)
-- How many other credentials the store holds besides the one the calls use: what `search` has to go through.
workloads.crowd = 200

-- The user name of the i-th other credential.
function workloads.name(i)
	return "user-" .. i
end

return workloads
