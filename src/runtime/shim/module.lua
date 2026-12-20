-- Lua 5.1's module, which needs the setfenv shim to set the caller's environment.
-- Lua 5.2's own module sets the caller's first upvalue, which in a bundle is not _ENV.
local function __mobun_module(name, ...)
  local loaded = package.loaded
  local m = loaded[name]
  if type(m) ~= "table" then
    -- selene: allow(global_usage)
    m = _G
    for part in string.gmatch(name, "[^.]+") do
      local field = rawget(m, part)
      if field == nil then
        field = {}
        rawset(m, part, field)
      elseif type(field) ~= "table" then
        error("name conflict for module '" .. name .. "'", 2)
      end
      m = field
    end
    loaded[name] = m
  end
  if m._NAME == nil then
    m._M = m
    m._NAME = name
    m._PACKAGE = string.match(name, "^(.*%.)") or ""
  end
  -- selene: allow(undefined_variable)
  __mobun_setfenv(2, m)
  for i = 1, select("#", ...) do
    (select(i, ...))(m)
  end
end
