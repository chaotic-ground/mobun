local loaded = {}
for _, name in ipairs({ "plugins.a", "plugins.b" }) do
  loaded[#loaded + 1] = require(name)
end
local suffix = ...
return table.concat(loaded, ","), require("extra" .. (suffix or ""))
