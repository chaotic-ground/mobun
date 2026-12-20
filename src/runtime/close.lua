-- Runs code under pcall and closes a <close> variable afterwards, for Lua before 5.4.
local __mobun_getmetatable = debug and debug.getmetatable or getmetatable
local __mobun_unpack = rawget(table, "unpack") or unpack
local __mobun_done = {}
local __mobun_break = {}
local __mobun_goto = {}

local function __mobun_closer(value)
  local metatable = __mobun_getmetatable(value)
  return type(metatable) == "table" and rawget(metatable, "__close") or nil
end

local function __mobun_closable(value, name)
  if value and not __mobun_closer(value) then
    error("variable '" .. name .. "' got a non-closable value", 2)
  end
end

local function __mobun_close(value, ok, ...)
  if value then
    local close = __mobun_closer(value)
    if close == nil then
      error("variable got a non-closable value", 0)
    end
    if ok then
      close(value, nil)
    else
      close(value, (...))
    end
  end
  if not ok then
    error((...), 0)
  end
  return ...
end

local function __mobun_pack(...)
  local packed = { ... }
  packed.n = select("#", ...)
  return packed
end
