local co = coroutine.create(function()
  coroutine.yield()
end)
coroutine.resume(co)
local _, running_closed = coroutine.resume(coroutine.create(function()
  return pcall(coroutine.close, coroutine.running())
end))
warn("not shown: warnings start off")
return table.concat({
  tostring(math.type(1)),
  tostring(math.type(1.5)),
  tostring(math.type("1")),
  tostring(math.tointeger(3.0) == 3),
  tostring(math.tointeger(3.5)),
  tostring(math.ult(1, -1)),
  tostring(math.ult(-1, 1)),
  tostring(math.maxinteger > 2 ^ 52),
  tostring(math.mininteger < -(2 ^ 52)),
  tostring(coroutine.close(co)),
  tostring(running_closed),
}, " ")
