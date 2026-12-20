-- setfenv and getfenv through the debug library, for functions that reach globals via _ENV.
local __mobun_getfenv = getfenv
local __mobun_setfenv = setfenv
if __mobun_setfenv == nil then
  local function env_index(f)
    local i = 1
    while true do
      local name = debug.getupvalue(f, i)
      if name == "_ENV" or name == nil then
        return name and i
      end
      i = i + 1
    end
  end
  -- The function at `f` levels above the shim's caller, or nil for level 0.
  local function env_function(f, name)
    if type(f) ~= "number" then
      return f
    end
    if f < 0 then
      error("bad argument #1 to '" .. name .. "' (level must be non-negative)", 3)
    end
    if f == 0 then
      return nil
    end
    local info = debug.getinfo(f + 2, "f")
    if info == nil then
      error("bad argument #1 to '" .. name .. "' (invalid level)", 3)
    end
    return info.func
  end
  __mobun_getfenv = function(f)
    f = env_function(f or 1, "getfenv")
    local index = f and env_index(f)
    if index == nil then
      -- selene: allow(global_usage)
      return _G
    end
    local _, env = debug.getupvalue(f, index)
    return env
  end
  __mobun_setfenv = function(f, env)
    f = env_function(f, "setfenv")
    if f == nil then
      error("setfenv cannot change the global environment on this runtime", 2)
    end
    local index = env_index(f)
    if index ~= nil then
      debug.upvaluejoin(f, index, function()
        return env
      end, 1)
    end
    return f
  end
end
