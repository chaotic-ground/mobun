local packed = table.pack(1, nil, 3)
local a, b, c = table.unpack({ 4, 5, 6 })
local moved = table.move({ 1, 2, 3 }, 1, 3, 2)
local chunk = load("return x", "chunk", "t", { x = 7 })
local binary = load("\27Lua", "chunk", "t")
local word = utf8.char(72, 233, 8364, 128512)
local points = {}
for _, code in utf8.codes(word) do
  points[#points + 1] = code
end
local ok, sum = xpcall(function(p, q)
  return p + q
end, debug.traceback, 2, 3)
return table.concat({
  packed.n,
  tostring(packed[2]),
  a + b + c,
  table.concat(moved, ","),
  chunk(),
  tostring(binary),
  tostring(ok),
  sum,
  string.rep("ab", 3, "-"),
  "[" .. string.rep("x", 0, "-") .. "]",
  string.format("%g %g %.3f", math.log(8, 2), math.log(100, 10), math.log(27, 3)),
  utf8.len(word),
  #word,
  table.concat(points, ","),
  utf8.offset(word, -1),
  tostring(utf8.len("\255")),
}, " ")
