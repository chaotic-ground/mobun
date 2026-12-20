-- Without to-be-closed variables there is nothing to close, so this only checks the state.
-- selene: allow(global_usage)
local __mobun_coroutine_status = (rawget(_G, "coroutine") or {}).status
local function __mobun_coroutine_close(co)
  local status = __mobun_coroutine_status(co)
  if status == "suspended" or status == "dead" then
    return true
  end
  error("cannot close a " .. status .. " coroutine", 2)
end
