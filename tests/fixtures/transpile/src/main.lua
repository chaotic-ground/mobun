local unit <const> = 10
local values = {
  7 // 2,
  -7 // 2,
  12 & 10,
  12 | 3,
  12 ~ 10,
  1 << 4,
  256 >> 4,
  ~0 & 255,
}
local closed = {}
local function open(name)
  return setmetatable({}, {
    __close = function()
      closed[#closed + 1] = name
    end,
  })
end
local function first()
  local a <close> = open("a")
  local b <close> = open("b")
  return "first"
end
local returned = first()
closed[#closed + 1] = returned
for i = 1, 3 do
  local _ <close> = open("loop" .. i)
  if i == 2 then
    goto skip
  end
  closed[#closed + 1] = "body" .. i
  ::skip::
end
for i = 1, 3 do
  local _ <close> = open("stop" .. i)
  if i == 2 then
    break
  end
end
local tries = 0
repeat
  tries = tries + 1
  local _ <close> = open("try" .. tries)
  local enough = tries == 2
until enough
local out = {}
for i = 1, #values do
  out[i] = string.format("%d", values[i])
end
for i = 1, 6 do
  if i % 2 == 0 then
    goto continue
  end
  if i > 4 then
    break
  end
  out[#out + 1] = i
  ::continue::
end
return table.concat(out, " ") .. " " .. table.concat(closed, ",") .. " " .. unit .. " \x41\z
  B\u{e9}"
