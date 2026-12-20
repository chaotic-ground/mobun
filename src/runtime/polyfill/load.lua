-- `load` of Lua 5.2: strings, a mode and an environment.
local __mobun_load_function, __mobun_loadstring, __mobun_setfenv = load, loadstring, setfenv
local function __mobun_load(chunk, name, mode, env)
  local fn, err
  if type(chunk) == "string" then
    local kind = string.sub(chunk, 1, 1) == "\027" and "binary" or "text"
    if mode ~= nil and not string.find(mode, string.sub(kind, 1, 1), 1, true) then
      return nil, "attempt to load a " .. kind .. " chunk (mode is '" .. mode .. "')"
    end
    fn, err = __mobun_loadstring(chunk, name)
  elseif __mobun_load_function ~= nil then
    fn, err = __mobun_load_function(chunk, name)
  else
    -- Luau has no `load`, so join the pieces for `loadstring`.
    local pieces = {}
    while true do
      local piece = chunk()
      if piece == nil or piece == "" then
        break
      end
      pieces[#pieces + 1] = piece
    end
    fn, err = __mobun_loadstring(table.concat(pieces), name)
  end
  if fn ~= nil and env ~= nil then
    __mobun_setfenv(fn, env)
  end
  return fn, err
end
