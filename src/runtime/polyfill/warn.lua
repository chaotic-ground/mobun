-- `warn` of Lua 5.4: off until "@on", and written to io.stderr where the host has it.
local __mobun_warn_on = false
local function __mobun_warn(...)
  if select("#", ...) == 0 then
    error("bad argument #1 to 'warn' (string expected, got no value)", 2)
  end
  local message = table.concat({ ... })
  if select("#", ...) == 1 and string.sub(message, 1, 1) == "@" then
    if message == "@on" then
      __mobun_warn_on = true
    elseif message == "@off" then
      __mobun_warn_on = false
    end
    return
  end
  -- Redis has no io and errors on reading an unset global.
  -- selene: allow(global_usage)
  local io = rawget(_G, "io")
  if __mobun_warn_on and io and io.stderr then
    io.stderr:write("Lua warning: ", message, "\n")
  end
end
