local __mobun_modules = {}
local __mobun_loaded = {}
local __mobun_loading = {}
local __mobun_host_require = require
local function __mobun_require(name)
  local loaded = __mobun_loaded[name]
  if loaded ~= nil then
    return loaded
  end
  local module = __mobun_modules[name]
  if module == nil then
    return __mobun_host_require(name)
  end
  if __mobun_loading[name] then
    error("loop or previous error loading module '" .. name .. "'", 2)
  end
  __mobun_loading[name] = true
  local result = module(name)
  __mobun_loading[name] = nil
  if result == nil then
    result = true
  end
  __mobun_loaded[name] = result
  return result
end
