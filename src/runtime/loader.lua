local __mobun_modules = {}
local __mobun_loaded = {}
local __mobun_loading = {}
local __mobun_included = {}
local function __mobun_load(key, name)
  local loaded = __mobun_loaded[key]
  if loaded ~= nil then
    return loaded
  end
  if __mobun_loading[key] then
    error("loop or previous error loading module '" .. name .. "'", 3)
  end
  __mobun_loading[key] = true
  local result = __mobun_modules[key](name)
  __mobun_loading[key] = nil
  if result == nil then
    result = true
  end
  __mobun_loaded[key] = result
  return result
end
local function __mobun_requirer(keys)
  return function(name)
    local key = keys[name] or __mobun_included[name]
    if key == nil then
      -- Defined by host_require.lua or no_host_require.lua, which the bundle puts first.
      -- selene: allow(undefined_variable)
      return __mobun_host_require(name)
    end
    return __mobun_load(key, name)
  end
end
