local M = { suffix = "!", loads = 0 }
_G.mobun_util_loads = (_G.mobun_util_loads or 0) + 1
M.loads = _G.mobun_util_loads
function M.upper(text)
  return string.upper(text)
end
return M
