local function run(code, env)
  local f = loadstring(code)
  setfenv(f, env)
  return f()
end

return {
  value = run("return x + 1", { x = 41 }),
  same_env = getfenv(1) == _G,
}
