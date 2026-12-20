-- `xpcall` of Lua 5.2, which passes extra arguments to the function.
local __mobun_xpcall_handler_only, __mobun_unpack = xpcall, unpack
local function __mobun_xpcall(f, handler, ...)
  local n = select("#", ...)
  if n == 0 then
    return __mobun_xpcall_handler_only(f, handler)
  end
  local args = { ... }
  return __mobun_xpcall_handler_only(function()
    return f(__mobun_unpack(args, 1, n))
  end, handler)
end
