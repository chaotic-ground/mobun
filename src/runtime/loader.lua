local __mobun_modules = {}
local __mobun_loaded = {}
local __mobun_loading = {}
local __mobun_host_require = require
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
  -- Like require, take what a module stored in package.loaded, as Lua 5.1's module does.
  if result == nil then
    result = package and package.loaded[name]
  end
  if result == nil then
    result = true
  end
  __mobun_loaded[key] = result
  return result
end
local function __mobun_requirer(keys)
  return function(name)
    local key = keys[name]
    if key == nil then
      return __mobun_host_require(name)
    end
    return __mobun_load(key, name)
  end
end
