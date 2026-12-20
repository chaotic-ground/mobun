local __mobun_package_seeall = package.seeall
  or function(m)
    local meta = getmetatable(m)
    if meta == nil then
      meta = {}
      setmetatable(m, meta)
    end
    -- selene: allow(global_usage)
    meta.__index = _G
  end
