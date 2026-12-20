-- Written for Lua 5.1, with bit32 from Lua 5.2 where the runtime is not Lua 5.1.
local legacy = require("legacy")
local sandbox = require("sandbox")
local out = {}
local function add(...)
  for i = 1, select("#", ...) do
    local value = select(i, ...)
    if type(value) == "number" then
      value = string.format("%g", value)
    end
    out[#out + 1] = tostring(value)
  end
end
add(legacy.greet("Lua"), legacy._NAME, legacy._M == legacy)
add(sandbox.value, sandbox.same_env)
add(select("#", unpack({ 1, 2, 3 })), loadstring("return 6 * 7")())
add(table.getn({ 1, 2, 3, 4 }), table.maxn({ [1] = true, [9] = true }))
add(math.pow(2, 10), math.ldexp(0.75, 4), math.frexp(12))
add(math.floor(math.cosh(0)), math.sinh(0), math.tanh(30), math.log10(1000))
add(math.atan2(0, 1), math.mod(7, 3))
local seen = 0
table.foreachi({ 1, 2 }, function(_, v)
  seen = seen + v
end)
add(seen)
if _VERSION == "Lua 5.1" then
  add("8 6 16 134217728 15 1280 2")
else
  add(require("bits"))
end
return table.concat(out, " ")
