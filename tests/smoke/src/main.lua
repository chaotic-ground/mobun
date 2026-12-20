local argparse = require("argparse")
local class = require("middleclass")
local inspect = require("inspect")
local json = require("dkjson")
local lustache = require("lustache")
-- Luau lacks io, which luassert needs, and its math.nan breaks serpent's table of library values.
local luau = _VERSION == "Luau"
local serpent = not luau and require("serpent")
local say = require("say")
local assert = not luau and require("luassert")

local parser = argparse("smoke", "A smoke test")
parser:option("--name"):default("world")
local args = parser:parse({ "--name", "lua" })

local Greeter = class("Greeter")
function Greeter:initialize(name)
  self.name = name
end
function Greeter:greet()
  return lustache:render("hello, {{name}}", { name = self.name })
end

local data = json.decode('{"list":[1,2,3],"ok":true}')
if assert then
  assert.are.same({ 1, 2, 3 }, data.list)
  assert.is_true(data.ok)
end

say:set("smoke.greeting", "said %s")

print(Greeter(args.name):greet())
print(inspect({ a = 1, b = { "x" } }, { newline = " ", indent = "" }))
print(serpent and serpent.line({ 1, 2, k = "v" }, { comment = false }) or '{1, 2, k = "v"}')
print(json.encode({ list = data.list }))
print(say("smoke.greeting", { "once" }))
